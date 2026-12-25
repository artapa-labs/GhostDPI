#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SniSpan {
    pub offset: usize,
    pub len: usize,
}

fn rd16(p: &[u8]) -> usize {
    ((p[0] as usize) << 8) | (p[1] as usize)
}

pub fn find_sni(buf: &[u8]) -> Option<SniSpan> {
    if buf.len() < 44 || buf[0] != 0x16 || buf[5] != 0x01 {
        return None;
    }
    let mut i = 43usize;
    let sid_len = buf[i] as usize;
    i = i.checked_add(1)?.checked_add(sid_len)?;
    if i + 2 > buf.len() {
        return None;
    }
    let cs_len = rd16(&buf[i..i + 2]);
    i = i.checked_add(2)?.checked_add(cs_len)?;
    if i + 1 > buf.len() {
        return None;
    }
    let comp_len = buf[i] as usize;
    i = i.checked_add(1)?.checked_add(comp_len)?;
    if i + 2 > buf.len() {
        return None;
    }
    let ext_len = rd16(&buf[i..i + 2]);
    i = i.checked_add(2)?;
    let end = i.saturating_add(ext_len).min(buf.len());

    while i + 4 <= end {
        let etype = rd16(&buf[i..i + 2]);
        let elen = rd16(&buf[i + 2..i + 4]);
        i += 4;
        if etype == 0 {
            if i + 5 > end || buf[i + 2] != 0 {
                return None;
            }
            let n = rd16(&buf[i + 3..i + 5]);
            if n == 0 || i + 5 + n > end {
                return None;
            }
            return Some(SniSpan {
                offset: i + 5,
                len: n,
            });
        }
        i = i.checked_add(elen)?;
    }
    None
}

pub fn extract_sni_string(buf: &[u8]) -> Option<String> {
    let span = find_sni(buf)?;
    let raw = std::str::from_utf8(&buf[span.offset..span.offset + span.len]).ok()?;
    normalize_domain(raw)
}

fn wrap_tls_record(ver_hi: u8, ver_lo: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(0x16);
    out.push(ver_hi);
    out.push(ver_lo);
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

pub fn split_tls_records_at_sni(buf: &[u8]) -> Option<Vec<Vec<u8>>> {
    if buf.len() < 10 || buf[0] != 0x16 || buf[5] != 0x01 {
        return None;
    }
    let rec_len = rd16(&buf[3..5]);
    if rec_len < 2 || 5 + rec_len > buf.len() {
        return None;
    }
    let payload = &buf[5..5 + rec_len];
    let trailing = &buf[5 + rec_len..];

    let cut = match find_sni(buf) {
        Some(span) if span.offset >= 5 && span.offset - 5 + (span.len / 2).max(1) < rec_len => {
            (span.offset - 5) + (span.len / 2).max(1)
        }
        _ => (rec_len / 2).max(1),
    };
    if cut == 0 || cut >= rec_len {
        return None;
    }

    let r1 = wrap_tls_record(buf[1], buf[2], &payload[..cut]);
    let mut r2 = wrap_tls_record(buf[1], buf[2], &payload[cut..]);
    if !trailing.is_empty() {
        r2.extend_from_slice(trailing);
    }
    Some(vec![r1, r2])
}

pub fn split_tls_records_multi(buf: &[u8]) -> Option<Vec<Vec<u8>>> {
    if buf.len() < 12 || buf[0] != 0x16 || buf[5] != 0x01 {
        return None;
    }
    let rec_len = rd16(&buf[3..5]);
    if rec_len < 4 || 5 + rec_len > buf.len() {
        return None;
    }
    let payload = &buf[5..5 + rec_len];
    let trailing = &buf[5 + rec_len..];

    let cut1 = 1usize;
    let cut2 = match find_sni(buf) {
        Some(span) if span.offset >= 5 && span.offset - 5 + (span.len / 2).max(1) < rec_len => {
            ((span.offset - 5) + (span.len / 2).max(1)).max(cut1 + 1)
        }
        _ => (rec_len / 2).max(cut1 + 1),
    };
    if cut2 >= rec_len {
        return split_tls_records_at_sni(buf);
    }

    let r1 = wrap_tls_record(buf[1], buf[2], &payload[..cut1]);
    let r2 = wrap_tls_record(buf[1], buf[2], &payload[cut1..cut2]);
    let mut r3 = wrap_tls_record(buf[1], buf[2], &payload[cut2..]);
    if !trailing.is_empty() {
        r3.extend_from_slice(trailing);
    }
    Some(vec![r1, r2, r3])
}

pub fn split_tcp_at_sni(buf: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if buf.len() < 6 {
        return None;
    }
    let cut = match find_sni(buf) {
        Some(span) => (span.offset + (span.len / 2).max(1)).min(buf.len() - 1),
        None => 2.min(buf.len() - 1),
    };
    if cut == 0 || cut >= buf.len() {
        return None;
    }
    Some((buf[..cut].to_vec(), buf[cut..].to_vec()))
}

pub fn mutate_http_hostcase(buf: &[u8]) -> Option<Vec<u8>> {
    const METHODS: &[&[u8]] = &[
        b"GET ",
        b"POST ",
        b"HEAD ",
        b"PUT ",
        b"DELETE ",
        b"OPTIONS ",
        b"PATCH ",
    ];
    if !METHODS.iter().any(|m| buf.starts_with(m)) {
        return None;
    }
    let header_end = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p + 2)
        .unwrap_or(buf.len());
    let head = &buf[..header_end];
    for idx in 0..head.len().saturating_sub(6) {
        if head[idx] == b'\r'
            && head[idx + 1] == b'\n'
            && head[idx + 2..idx + 6].eq_ignore_ascii_case(b"host")
            && head.get(idx + 6) == Some(&b':')
        {
            let mut out = buf.to_vec();
            out[idx + 2..idx + 6].copy_from_slice(b"hOsT");
            return Some(out);
        }
    }
    None
}

pub fn is_quic_initial(pkt: &[u8]) -> bool {
    pkt.len() >= 1200 && (pkt[0] & 0xC0) == 0xC0
}

pub fn normalize_domain(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    {
        s = rest;
    }
    if let Some((before_slash, _)) = s.split_once('/') {
        s = before_slash;
    }
    if let Some((before_port, _)) = s.split_once(':') {
        s = before_port;
    }
    let s = s.trim_matches('.').to_ascii_lowercase();
    if s.is_empty()
        || s.len() > 253
        || s.starts_with('-')
        || s.ends_with('-')
        || s.contains("..")
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    Some(s)
}

fn domain_matches(host: &str, rule: &str) -> bool {
    if host == rule {
        return true;
    }
    host.len() > rule.len()
        && host.ends_with(rule)
        && host.as_bytes()[host.len() - rule.len() - 1] == b'.'
}

pub fn should_apply_dpi(
    host: Option<&str>,
    list_mode: &str,
    exclude: &[String],
    include: &[String],
) -> bool {
    let norm = host.and_then(normalize_domain);
    if list_mode.eq_ignore_ascii_case("include") {
        let Some(h) = norm.as_deref() else {
            return false;
        };
        return include.iter().any(|r| domain_matches(h, r));
    }
    if let Some(h) = norm.as_deref() {
        if exclude.iter().any(|r| domain_matches(h, r)) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_client_hello(sni: &str) -> Vec<u8> {
        let sni_bytes = sni.as_bytes();
        let mut ext = Vec::new();
        ext.extend_from_slice(&0u16.to_be_bytes());
        ext.extend_from_slice(&((sni_bytes.len() + 5) as u16).to_be_bytes());
        ext.extend_from_slice(&((sni_bytes.len() + 3) as u16).to_be_bytes());
        ext.push(0);
        ext.extend_from_slice(&(sni_bytes.len() as u16).to_be_bytes());
        ext.extend_from_slice(sni_bytes);
        ext.extend_from_slice(&43u16.to_be_bytes());
        ext.extend_from_slice(&3u16.to_be_bytes());
        ext.push(2);
        ext.extend_from_slice(&0x0304u16.to_be_bytes());

        let mut body = Vec::new();
        body.extend_from_slice(&0x0303u16.to_be_bytes());
        body.extend_from_slice(&[0x11u8; 32]);
        body.push(0);
        body.extend_from_slice(&2u16.to_be_bytes());
        body.extend_from_slice(&0x1301u16.to_be_bytes());
        body.push(1);
        body.push(0);
        body.extend_from_slice(&(ext.len() as u16).to_be_bytes());
        body.extend_from_slice(&ext);

        let hs_len = body.len();
        let mut hs = Vec::with_capacity(4 + hs_len);
        hs.push(0x01);
        hs.push(((hs_len >> 16) & 0xFF) as u8);
        hs.push(((hs_len >> 8) & 0xFF) as u8);
        hs.push((hs_len & 0xFF) as u8);
        hs.extend_from_slice(&body);

        let mut rec = Vec::with_capacity(5 + hs.len());
        rec.push(0x16);
        rec.extend_from_slice(&0x0301u16.to_be_bytes());
        rec.extend_from_slice(&(hs.len() as u16).to_be_bytes());
        rec.extend_from_slice(&hs);
        rec
    }

    fn reassemble_tls_records(records: &[Vec<u8>]) -> Vec<u8> {
        let mut payload = Vec::new();
        for r in records {
            assert!(r.len() >= 6, "record too short");
            assert_eq!(r[0], 0x16, "handshake record type");
            let rlen = u16::from_be_bytes([r[3], r[4]]) as usize;
            assert_eq!(rlen, r.len() - 5, "record length header mismatch");
            payload.extend_from_slice(&r[5..]);
        }
        payload
    }

    #[test]
    fn finds_sni_and_splits_into_valid_two_and_three_tls_records() {
        let hello = build_sample_client_hello("example.ghostdpi.test");
        let span = find_sni(&hello).expect("SNI must be found");
        assert_eq!(&hello[span.offset..span.offset + span.len], b"example.ghostdpi.test");

        let two = split_tls_records_at_sni(&hello).expect("2-record split");
        assert_eq!(two.len(), 2);
        assert!(!two[0].windows(21).any(|w| w == b"example.ghostdpi.test"));
        assert!(!two[1].windows(21).any(|w| w == b"example.ghostdpi.test"));
        assert_eq!(reassemble_tls_records(&two), &hello[5..]);

        let three = split_tls_records_multi(&hello).expect("3-record split");
        assert_eq!(three.len(), 3);
        for rec in &three {
            assert!(!rec.windows(21).any(|w| w == b"example.ghostdpi.test"));
        }
        assert_eq!(reassemble_tls_records(&three), &hello[5..]);
    }

    #[test]
    fn preserves_trailing_bytes_after_first_tls_record() {
        let mut hello = build_sample_client_hello("api.example.org");
        hello.extend_from_slice(b"EXTRA");
        let two = split_tls_records_at_sni(&hello).unwrap();
        assert_eq!(two.len(), 2);
        assert!(two[1].ends_with(b"EXTRA"));
    }

    #[test]
    fn tcp_split_http_hostcase_quic_and_hostlists_work() {
        let hello = build_sample_client_hello("media.example.net");
        let (a, b) = split_tcp_at_sni(&hello).unwrap();
        assert_eq!([a.as_slice(), b.as_slice()].concat(), hello);
        assert!(!a.windows(17).any(|w| w == b"media.example.net"));
        assert!(!b.windows(17).any(|w| w == b"media.example.net"));

        let req = b"GET / HTTP/1.1\r\nHost: example.com\r\nUser-Agent: test\r\n\r\n";
        let mutated = mutate_http_hostcase(req).unwrap();
        assert_eq!(mutated.len(), req.len());
        assert!(mutated.windows(6).any(|w| w == b"hOsT: "));

        let mut quic = vec![0u8; 1200];
        quic[0] = 0xC3;
        assert!(is_quic_initial(&quic));
        assert!(!is_quic_initial(&quic[..1199]));
        quic[0] = 0x40;
        assert!(!is_quic_initial(&quic));

        let ex = vec!["garanti.com.tr".to_string(), "turkiye.gov.tr".to_string()];
        assert!(!should_apply_dpi(Some("sub.garanti.com.tr"), "exclude", &ex, &[]));
        assert!(!should_apply_dpi(Some("GARANTI.COM.TR"), "exclude", &ex, &[]));
        assert!(should_apply_dpi(Some("notgaranti.com.tr"), "exclude", &ex, &[]));

        let inc = vec!["example.org".to_string()];
        assert!(should_apply_dpi(Some("cdn.example.org"), "include", &[], &inc));
        assert!(!should_apply_dpi(Some("other.org"), "include", &[], &inc));
        assert!(!should_apply_dpi(None, "include", &[], &inc));
    }
}
