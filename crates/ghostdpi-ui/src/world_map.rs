//! High-detail halftone dotted world map + dithered Gaussian ambient emerald blooms,
//! rendered directly at exact 1:1 physical monitor pixels.
//!
//! Two software-renderer problems solved together in one cached 1:1 opaque framebuffer:
//! 1. Slint's `renderer-software` uses nearest-neighbor sampling on scaled images -> rendering at
//!    exact `(stage_phys_w, stage_phys_h)` hits `draw_contiguous_pixels` with zero distortion.
//! 2. 8-bit un-dithered dark `@radial-gradient` layers show visible concentric banding ("rings")
//!    and box-clipping seams on dark `#060606` obsidian grounds -> computing true exponential
//!    Gaussian blooms with Interleaved Gradient Noise (IGN) 1-LSB dithering produces silky,
//!    cinema-smooth light falloff with zero banding and zero box edges.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

struct Poly {
    min_lon: f32,
    max_lon: f32,
    min_lat: f32,
    max_lat: f32,
    pts: &'static [(f32, f32)],
}

impl Poly {
    const fn new(pts: &'static [(f32, f32)]) -> Self {
        let mut min_lon = 180.0_f32;
        let mut max_lon = -180.0_f32;
        let mut min_lat = 90.0_f32;
        let mut max_lat = -90.0_f32;
        let mut i = 0;
        while i < pts.len() {
            let (lon, lat) = pts[i];
            if lon < min_lon {
                min_lon = lon;
            }
            if lon > max_lon {
                max_lon = lon;
            }
            if lat < min_lat {
                min_lat = lat;
            }
            if lat > max_lat {
                max_lat = lat;
            }
            i += 1;
        }
        Self {
            min_lon,
            max_lon,
            min_lat,
            max_lat,
            pts,
        }
    }

    #[inline]
    fn contains(&self, lon: f32, lat: f32) -> bool {
        if lon < self.min_lon || lon > self.max_lon || lat < self.min_lat || lat > self.max_lat {
            return false;
        }
        let mut inside = false;
        let n = self.pts.len();
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = self.pts[i];
            let (xj, yj) = self.pts[j];
            if ((yi > lat) != (yj > lat))
                && (lon < (xj - xi) * (lat - yi) / (yj - yi + 1e-7) + xi)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

// High-detail continent & island polygons (lon, lat in degrees)
const NORTH_AMERICA: &[(f32, f32)] = &[
    (-168.1, 65.6), (-166.2, 68.1), (-162.5, 69.8), (-156.6, 71.3), (-151.0, 70.5),
    (-145.5, 70.1), (-141.0, 69.6), (-135.5, 69.3), (-128.5, 70.1), (-122.0, 69.5),
    (-115.0, 68.7), (-106.5, 68.3), (-98.0, 68.4), (-92.5, 69.5), (-86.0, 69.6),
    (-81.8, 66.8), (-84.5, 65.2), (-89.0, 63.8), (-94.2, 61.5), (-94.8, 58.8),
    (-91.5, 57.1), (-86.5, 55.6), (-82.2, 54.9), (-80.5, 51.6), (-78.8, 51.4),
    (-79.0, 54.6), (-77.4, 58.6), (-78.0, 62.3), (-74.0, 62.2), (-70.0, 60.8),
    (-68.5, 58.4), (-65.4, 59.8), (-63.5, 59.2), (-60.5, 56.2), (-55.8, 52.1),
    (-58.8, 50.4), (-64.8, 50.2), (-68.5, 49.0), (-64.6, 48.2), (-64.0, 46.5),
    (-61.2, 45.8), (-60.2, 45.2), (-65.8, 43.5), (-66.3, 44.6), (-67.0, 45.0),
    (-70.2, 43.5), (-70.0, 41.7), (-71.5, 41.3), (-74.0, 40.5), (-75.1, 38.8),
    (-75.7, 36.8), (-75.5, 35.2), (-78.5, 33.8), (-81.1, 31.8), (-81.2, 29.2),
    (-80.1, 25.5), (-81.2, 25.1), (-82.3, 27.2), (-82.8, 28.9), (-84.6, 29.9),
    (-87.8, 30.2), (-89.5, 29.1), (-91.5, 29.5), (-94.5, 29.5), (-97.2, 27.7),
    (-97.4, 25.8), (-97.8, 22.3), (-96.4, 19.3), (-93.4, 18.4), (-90.6, 19.5),
    (-90.3, 21.2), (-87.1, 21.5), (-87.6, 18.6), (-88.4, 16.0), (-85.8, 15.9),
    (-83.4, 15.0), (-83.7, 11.4), (-82.8, 9.6), (-80.0, 9.4), (-77.4, 8.6),
    (-78.0, 7.6), (-80.4, 7.4), (-82.8, 8.2), (-85.5, 9.8), (-87.4, 12.9),
    (-90.5, 13.8), (-93.5, 15.6), (-97.2, 15.8), (-102.2, 18.0), (-105.5, 20.5),
    (-106.5, 23.2), (-109.2, 25.9), (-112.5, 29.5), (-114.6, 31.6), (-113.0, 28.0),
    (-111.2, 24.6), (-109.8, 22.9), (-110.9, 23.4), (-112.4, 26.2), (-114.3, 28.0),
    (-115.8, 30.3), (-117.1, 32.5), (-119.5, 34.4), (-121.8, 36.5), (-122.6, 38.0),
    (-124.2, 40.5), (-124.5, 43.0), (-124.0, 46.2), (-124.7, 48.4), (-123.0, 49.2),
    (-127.0, 51.0), (-130.5, 54.4), (-135.2, 57.3), (-139.8, 59.5), (-146.5, 60.8),
    (-151.6, 59.5), (-155.5, 57.5), (-162.8, 55.0), (-160.5, 57.5), (-158.0, 58.8),
    (-161.8, 59.6), (-165.8, 61.8), (-162.2, 63.8), (-166.5, 64.5),
];

const BAFFIN: &[(f32, f32)] = &[
    (-82.5, 70.5), (-77.0, 72.8), (-71.5, 71.8), (-64.0, 67.6), (-62.0, 63.2),
    (-65.5, 62.2), (-71.5, 64.2), (-77.2, 66.2), (-82.0, 69.2),
];
const VICTORIA_ISL: &[(f32, f32)] = &[
    (-118.2, 72.5), (-108.0, 73.2), (-102.8, 70.0), (-107.5, 68.7), (-116.5, 70.0),
];
const ELLESMERE: &[(f32, f32)] = &[
    (-88.5, 81.2), (-70.0, 82.8), (-64.0, 80.5), (-70.0, 77.2), (-81.0, 76.2), (-88.5, 78.2),
];
const BANKS_ISL: &[(f32, f32)] = &[
    (-125.0, 73.8), (-119.5, 74.2), (-118.5, 72.0), (-123.5, 71.4),
];
const NEWFOUNDLAND: &[(f32, f32)] = &[
    (-59.3, 47.7), (-56.0, 51.6), (-53.0, 48.2), (-52.8, 46.8), (-55.8, 46.9),
];
const VANCOUVER_ISL: &[(f32, f32)] = &[
    (-128.2, 50.8), (-125.0, 49.8), (-123.3, 48.4), (-125.6, 48.9),
];
const GREENLAND: &[(f32, f32)] = &[
    (-44.0, 59.8), (-49.5, 62.2), (-52.5, 65.5), (-53.8, 68.8), (-56.2, 73.2),
    (-68.5, 76.4), (-64.5, 80.5), (-52.0, 82.4), (-34.0, 83.4), (-17.5, 81.6),
    (-18.8, 76.5), (-21.8, 71.0), (-29.5, 68.2), (-36.5, 65.5), (-41.5, 62.5),
];
const CUBA: &[(f32, f32)] = &[
    (-84.9, 21.9), (-82.2, 23.1), (-78.0, 22.2), (-74.2, 20.2), (-77.2, 19.8), (-81.5, 21.8),
];
const HISPANIOLA: &[(f32, f32)] = &[
    (-74.4, 18.4), (-71.5, 19.9), (-68.4, 18.6), (-71.3, 17.8),
];
const JAMAICA: &[(f32, f32)] = &[
    (-78.3, 18.3), (-76.3, 18.2), (-76.4, 17.8), (-78.2, 17.9),
];
const PUERTO_RICO: &[(f32, f32)] = &[
    (-67.2, 18.4), (-65.6, 18.4), (-65.7, 17.9), (-67.1, 18.0),
];

const SOUTH_AMERICA: &[(f32, f32)] = &[
    (-77.4, 8.6), (-75.5, 10.7), (-71.8, 12.2), (-68.5, 10.6), (-62.0, 10.5),
    (-58.2, 6.8), (-52.2, 4.6), (-49.6, 0.4), (-45.0, -1.6), (-40.6, -2.8),
    (-35.2, -5.8), (-34.8, -8.3), (-37.0, -11.2), (-38.8, -14.5), (-39.8, -18.8),
    (-41.0, -22.9), (-44.5, -23.1), (-48.5, -26.4), (-49.8, -29.8), (-53.4, -34.0),
    (-57.6, -35.0), (-56.8, -38.4), (-62.0, -39.5), (-65.0, -42.5), (-65.5, -45.2),
    (-67.6, -47.6), (-68.6, -51.6), (-66.2, -54.8), (-69.6, -55.5), (-73.4, -53.2),
    (-75.2, -48.6), (-73.6, -43.5), (-73.4, -37.6), (-71.6, -33.0), (-71.4, -28.0),
    (-70.5, -22.4), (-70.5, -18.4), (-75.4, -15.2), (-78.0, -11.0), (-81.3, -4.9),
    (-80.0, -2.5), (-79.5, 1.5), (-77.5, 4.5), (-78.0, 7.6),
];
const FALKLANDS: &[(f32, f32)] = &[
    (-61.2, -51.3), (-57.8, -51.4), (-58.2, -52.2), (-60.8, -52.2),
];

const ICELAND: &[(f32, f32)] = &[
    (-24.4, 65.5), (-22.0, 66.4), (-16.0, 66.3), (-13.6, 65.1), (-15.2, 63.8), (-22.6, 63.9),
];
const GREAT_BRITAIN: &[(f32, f32)] = &[
    (-5.6, 50.1), (-4.6, 51.4), (-5.2, 52.0), (-4.0, 53.3), (-3.2, 54.6),
    (-5.2, 55.6), (-5.8, 57.8), (-3.2, 58.6), (-1.8, 57.6), (-2.2, 55.8),
    (-0.2, 53.8), (1.7, 52.5), (1.3, 51.1), (-1.6, 50.6),
];
const IRELAND: &[(f32, f32)] = &[
    (-10.2, 51.8), (-9.8, 54.2), (-6.2, 55.2), (-5.8, 53.3), (-6.4, 52.2), (-8.5, 51.6),
];
const NOVAYA_ZEMLYA: &[(f32, f32)] = &[
    (52.5, 71.0), (56.0, 74.5), (65.0, 76.8), (68.5, 76.4), (60.5, 73.2), (55.0, 70.6),
];
const SVALBARD: &[(f32, f32)] = &[
    (11.0, 79.6), (20.5, 80.2), (24.0, 78.2), (16.5, 76.8), (11.5, 78.0),
];

const EURASIA: &[(f32, f32)] = &[
    (-9.4, 38.7), (-8.8, 42.2), (-9.2, 43.4), (-1.8, 43.4), (-1.2, 46.2), (-4.7, 48.4),
    (-1.8, 49.6), (1.8, 51.0), (4.8, 53.1), (8.5, 54.0), (8.2, 56.8), (10.5, 57.7),
    (10.8, 54.6), (14.2, 54.0), (18.8, 54.8), (21.5, 56.5), (24.0, 57.6), (24.6, 59.5),
    (29.8, 60.0), (21.6, 60.5), (21.4, 63.6), (25.2, 65.7), (21.2, 64.5), (17.5, 61.4),
    (18.5, 59.4), (16.4, 56.2), (13.0, 55.5), (12.0, 57.5), (10.7, 59.8), (8.0, 58.1),
    (5.1, 59.5), (5.5, 62.3), (10.5, 64.5), (14.8, 68.4), (20.0, 70.2), (26.2, 71.1),
    (31.2, 70.0), (40.5, 67.0), (34.8, 66.5), (38.0, 64.5), (41.0, 66.0), (44.0, 68.5),
    (53.0, 68.2), (61.0, 69.8), (68.0, 69.2), (71.5, 72.8), (78.0, 72.2), (85.0, 73.6),
    (95.0, 76.2), (104.5, 77.6), (112.0, 74.0), (124.0, 73.5), (136.0, 71.5), (148.0, 71.8),
    (162.0, 69.6), (174.0, 68.8), (180.0, 66.5),
    (178.0, 62.5), (170.0, 60.0), (163.0, 58.5), (162.5, 56.0), (156.8, 51.0), (155.5, 56.0),
    (160.5, 60.5), (152.0, 59.5), (142.0, 59.2), (136.0, 54.5), (141.0, 53.0), (139.0, 47.0),
    (135.2, 43.2), (131.0, 42.8), (127.5, 39.2), (129.4, 35.1), (126.4, 34.6), (126.5, 37.5),
    (124.5, 39.8), (121.2, 38.9), (122.0, 40.8), (119.5, 39.8), (118.0, 38.2), (122.5, 37.3),
    (120.2, 35.8), (121.8, 31.2), (121.5, 28.0), (119.5, 25.0), (116.5, 23.2), (113.5, 22.1),
    (110.2, 20.4), (108.0, 21.5), (105.8, 19.5), (108.8, 15.8), (109.4, 12.2), (106.5, 9.5),
    (104.8, 8.7), (103.5, 10.6), (100.8, 13.4), (100.0, 10.5), (102.5, 6.0), (103.9, 1.3),
    (101.0, 3.2), (99.8, 6.8), (98.4, 10.0), (97.5, 16.2), (94.5, 16.0), (92.5, 20.8),
    (89.0, 22.0), (85.8, 19.8), (80.3, 13.0), (77.5, 8.1), (75.0, 12.8), (72.8, 19.0),
    (72.5, 21.8), (69.0, 22.5), (67.0, 24.8), (62.0, 25.2), (57.0, 26.0), (52.5, 27.5),
    (48.5, 30.0), (50.5, 26.0), (55.5, 25.5), (59.5, 22.5), (56.5, 18.0), (52.0, 15.5),
    (45.0, 12.8), (43.4, 12.7), (41.0, 17.0), (38.8, 22.0), (35.0, 28.0), (34.5, 29.5),
    (33.2, 28.1), (32.5, 31.2), (34.8, 32.0), (35.8, 34.5), (36.1, 36.7),
    (34.5, 36.4), (32.5, 36.1), (30.5, 36.8), (29.0, 36.6), (27.3, 37.0), (26.6, 38.5),
    (26.2, 39.8), (27.1, 40.6), (26.0, 40.7), (23.8, 40.6), (23.6, 38.0), (22.5, 36.5),
    (21.2, 37.8), (20.2, 40.2), (18.8, 42.3), (15.0, 44.5), (13.6, 45.7), (12.4, 44.6),
    (14.2, 42.4), (16.5, 41.2), (18.4, 40.0), (16.8, 39.5), (15.7, 38.0), (14.2, 40.4),
    (12.2, 42.0), (10.3, 43.6), (8.8, 44.4), (5.2, 43.3), (3.1, 42.4), (0.8, 40.8),
    (-0.4, 38.3), (-2.2, 36.8), (-5.5, 36.0), (-8.9, 37.0),
];

const AFRICA: &[(f32, f32)] = &[
    (-5.8, 35.8), (-1.5, 35.2), (3.0, 36.8), (10.5, 37.0), (11.2, 33.2), (15.5, 32.2),
    (20.0, 31.0), (25.0, 31.6), (32.3, 31.2), (33.5, 28.0), (37.2, 21.5), (41.0, 15.0),
    (43.3, 12.6), (48.5, 11.4), (51.3, 11.8), (49.0, 6.5), (45.2, 2.0), (41.0, -2.0),
    (39.4, -6.5), (40.5, -11.0), (40.5, -15.0), (35.0, -20.0), (35.4, -24.0), (32.8, -26.8),
    (30.5, -30.5), (26.0, -33.9), (20.0, -34.8), (18.4, -34.0), (17.5, -30.0), (14.8, -24.0),
    (12.2, -17.5), (13.3, -12.0), (12.0, -6.0), (9.2, -1.0), (9.6, 3.8), (6.0, 4.3),
    (2.5, 6.4), (-3.0, 5.2), (-7.8, 4.4), (-11.5, 6.8), (-14.5, 10.5), (-16.8, 13.5),
    (-17.5, 14.8), (-16.2, 18.0), (-16.8, 21.5), (-13.5, 27.5), (-9.6, 30.5), (-7.5, 33.6),
];
const MADAGASCAR: &[(f32, f32)] = &[
    (49.3, -12.2), (50.3, -15.5), (48.0, -21.0), (47.0, -25.1), (44.0, -25.2), (43.5, -20.5), (46.0, -15.8),
];
const SICILY: &[(f32, f32)] = &[(12.4, 37.8), (15.6, 38.2), (15.1, 36.7)];
const SARDINIA: &[(f32, f32)] = &[(8.2, 41.2), (9.8, 41.1), (9.6, 39.0), (8.4, 39.0)];
const CORSICA: &[(f32, f32)] = &[(8.6, 42.9), (9.5, 42.9), (9.4, 41.4), (8.7, 41.6)];
const CRETE: &[(f32, f32)] = &[(23.6, 35.5), (26.3, 35.3), (25.0, 34.9), (23.7, 35.2)];
const CYPRUS: &[(f32, f32)] = &[(32.3, 35.0), (34.4, 35.6), (33.8, 34.7), (32.5, 34.7)];
const SRI_LANKA: &[(f32, f32)] = &[(79.8, 9.5), (81.8, 7.5), (80.5, 6.0), (79.7, 7.5)];
const TAIWAN: &[(f32, f32)] = &[(121.5, 25.2), (121.6, 22.8), (120.7, 22.0), (120.1, 23.6)];
const HAINAN: &[(f32, f32)] = &[(109.0, 19.8), (111.0, 19.6), (109.8, 18.3), (108.6, 18.8)];
const HOKKAIDO: &[(f32, f32)] = &[(140.2, 41.8), (141.7, 45.4), (145.4, 43.3), (143.2, 42.0)];
const HONSHU: &[(f32, f32)] = &[
    (131.0, 34.2), (135.5, 34.6), (137.0, 37.2), (140.0, 41.2), (142.0, 39.5),
    (140.9, 35.8), (138.8, 34.7), (135.5, 33.5), (131.2, 33.9),
];
const KYUSHU: &[(f32, f32)] = &[(129.8, 33.4), (131.7, 33.2), (131.3, 31.3), (130.0, 31.4)];
const SAKHALIN: &[(f32, f32)] = &[(142.0, 54.0), (143.5, 51.0), (143.0, 46.5), (141.8, 47.0), (142.0, 51.5)];
const LUZON: &[(f32, f32)] = &[(120.0, 18.4), (122.4, 18.2), (124.0, 13.0), (122.0, 13.4), (120.0, 15.0)];
const MINDANAO: &[(f32, f32)] = &[(122.2, 7.0), (125.5, 9.6), (126.5, 7.0), (125.2, 5.6), (123.5, 6.8)];
const SUMATRA: &[(f32, f32)] = &[
    (95.3, 5.5), (99.5, 3.2), (104.5, -1.5), (105.8, -5.8), (103.5, -5.2), (99.8, -1.0), (96.0, 3.8),
];
const JAVA: &[(f32, f32)] = &[(105.5, -6.4), (114.4, -7.8), (114.2, -8.6), (106.2, -7.2)];
const BORNEO: &[(f32, f32)] = &[
    (109.2, 1.5), (115.2, 5.2), (118.8, 6.2), (118.8, 1.2), (116.2, -3.6), (111.5, -3.2), (109.5, -1.2),
];
const SULAWESI: &[(f32, f32)] = &[(119.5, -5.4), (121.0, -1.5), (125.0, 1.4), (122.0, -0.5), (122.8, -4.5)];
const NEW_GUINEA: &[(f32, f32)] = &[
    (131.0, -1.4), (135.5, -2.5), (141.0, -2.6), (147.0, -6.5), (150.5, -10.3),
    (147.0, -9.8), (142.5, -8.5), (138.0, -8.2), (134.0, -4.2),
];
const AUSTRALIA: &[(f32, f32)] = &[
    (114.0, -22.0), (122.2, -18.0), (129.0, -14.8), (131.5, -11.6), (136.8, -12.3),
    (136.0, -15.5), (141.0, -17.5), (142.5, -10.8), (145.5, -15.2), (149.2, -21.2),
    (153.5, -26.5), (153.2, -30.5), (151.3, -33.8), (149.8, -37.5), (145.0, -38.5),
    (140.5, -37.8), (136.0, -35.0), (131.0, -31.8), (124.0, -33.2), (118.0, -35.0),
    (115.0, -34.2), (115.5, -31.5), (113.5, -26.0),
];
const TASMANIA: &[(f32, f32)] = &[(144.8, -40.8), (148.3, -41.0), (147.0, -43.5), (145.2, -42.6)];
const NZ_NORTH: &[(f32, f32)] = &[(173.0, -34.5), (178.4, -37.7), (175.3, -41.4), (173.8, -39.2), (174.5, -36.8)];
const NZ_SOUTH: &[(f32, f32)] = &[(172.7, -40.8), (174.2, -41.8), (170.5, -45.8), (167.2, -46.2), (166.5, -45.5), (170.8, -42.5)];

const BLACK_SEA: &[(f32, f32)] = &[
    (27.7, 41.2), (28.6, 43.2), (30.5, 46.2), (33.5, 45.4), (36.5, 45.2),
    (38.5, 47.0), (39.5, 46.5), (38.0, 44.5), (41.5, 42.5), (41.5, 41.2),
    (37.5, 41.2), (35.0, 42.0), (31.5, 41.3),
];
const CASPIAN_SEA: &[(f32, f32)] = &[
    (47.2, 46.2), (51.5, 47.0), (53.5, 45.5), (52.5, 42.0), (54.0, 39.5),
    (53.5, 37.0), (49.5, 37.4), (49.0, 39.2), (50.2, 40.4), (48.5, 42.2), (47.5, 44.0),
];
const GREAT_LAKES: &[(f32, f32)] = &[
    (-92.0, 46.8), (-89.0, 48.5), (-84.5, 47.5), (-81.5, 45.5), (-82.5, 43.0),
    (-85.5, 43.0), (-87.5, 42.0), (-88.0, 45.2),
];

const LAND: &[Poly] = &[
    Poly::new(NORTH_AMERICA),
    Poly::new(BAFFIN),
    Poly::new(VICTORIA_ISL),
    Poly::new(ELLESMERE),
    Poly::new(BANKS_ISL),
    Poly::new(NEWFOUNDLAND),
    Poly::new(VANCOUVER_ISL),
    Poly::new(GREENLAND),
    Poly::new(CUBA),
    Poly::new(HISPANIOLA),
    Poly::new(JAMAICA),
    Poly::new(PUERTO_RICO),
    Poly::new(SOUTH_AMERICA),
    Poly::new(FALKLANDS),
    Poly::new(ICELAND),
    Poly::new(GREAT_BRITAIN),
    Poly::new(IRELAND),
    Poly::new(NOVAYA_ZEMLYA),
    Poly::new(SVALBARD),
    Poly::new(EURASIA),
    Poly::new(AFRICA),
    Poly::new(MADAGASCAR),
    Poly::new(SICILY),
    Poly::new(SARDINIA),
    Poly::new(CORSICA),
    Poly::new(CRETE),
    Poly::new(CYPRUS),
    Poly::new(SRI_LANKA),
    Poly::new(TAIWAN),
    Poly::new(HAINAN),
    Poly::new(HOKKAIDO),
    Poly::new(HONSHU),
    Poly::new(KYUSHU),
    Poly::new(SAKHALIN),
    Poly::new(LUZON),
    Poly::new(MINDANAO),
    Poly::new(SUMATRA),
    Poly::new(JAVA),
    Poly::new(BORNEO),
    Poly::new(SULAWESI),
    Poly::new(NEW_GUINEA),
    Poly::new(AUSTRALIA),
    Poly::new(TASMANIA),
    Poly::new(NZ_NORTH),
    Poly::new(NZ_SOUTH),
];

const WATER_HOLES: &[Poly] = &[
    Poly::new(BLACK_SEA),
    Poly::new(CASPIAN_SEA),
    Poly::new(GREAT_LAKES),
];

#[inline]
fn is_land(lon: f32, lat: f32) -> bool {
    for hole in WATER_HOLES {
        if hole.contains(lon, lat) {
            return false;
        }
    }
    for poly in LAND {
        if poly.contains(lon, lat) {
            return true;
        }
    }
    false
}

#[inline]
fn miller_y(lat_deg: f32) -> f32 {
    let rad = lat_deg.to_radians();
    1.25 * (0.8 * rad).tan().asinh()
}

#[inline]
fn inv_miller_lat(my: f32) -> f32 {
    ((my / 1.25).sinh().atan() / 0.8).to_degrees()
}

/// High-frequency Interleaved Gradient Noise (Jimenez 2014) in [-0.5, 0.5)
/// Eliminates all 8-bit dark-mode radial gradient banding invisibly.
#[inline]
fn ign_dither(x: u32, y: u32) -> f32 {
    let xf = x as f32;
    let yf = y as f32;
    let v = (52.982_918_f32 * ((0.067_110_56_f32 * xf + 0.005_837_15_f32 * yf).fract())).fract();
    v - 0.5
}

/// Renders the complete opaque 1:1 physical-DPI atmospheric stage backdrop:
/// - Pure obsidian `#060606` base
/// - Exponential Gaussian multi-layer emerald/teal blooms (IGN-dithered -> zero concentric rings)
/// - Pixel-symmetric round micro-dot halftone world map with 3x3 coastline sub-sampling
/// - Soft optical reading pocket behind hero/header copy so text separates effortlessly
pub fn render_stage_backdrop(
    phys_w: u32,
    phys_h: u32,
    scale_factor: f32,
    protection_on: bool,
    is_overview: bool,
    is_admin: bool,
) -> Image {
    let w = phys_w.clamp(64, 4096);
    let h = phys_h.clamp(64, 4096);
    let scale = scale_factor.clamp(1.0, 3.0);
    let wf = w as f32;
    let hf = h as f32;

    // 1. Pre-compute crisp halftone micro-dot coverage buffer (0.0..1.0 per pixel)
    let mut dot_alpha = vec![0.0_f32; (w as usize) * (h as usize)];

    let pitch = (5.5 * scale).round().max(5.0) as i32;
    let pitch_f = pitch as f32;
    let base_radius = (1.32 * scale).clamp(1.28, 3.8);

    let map_aspect = 1.92_f32;
    let map_w = wf.max(hf * 1.25) * 1.16;
    let map_h = map_w / map_aspect;
    let origin_x = (wf - map_w) * 0.50;
    let origin_y = (hf - map_h) * 0.52;

    let lon_min = -168.0_f32;
    let lon_max = 180.0_f32;
    let my_min = miller_y(-55.0);
    let my_max = miller_y(77.0);

    let cols = (w as i32) / pitch;
    let rows = (h as i32) / pitch;
    let offset_x = ((w as i32) - cols * pitch) / 2;
    let offset_y = ((h as i32) - rows * pitch) / 2;

    // Exact vertical anchors for shield halo & hero subtitle reading pocket
    // (accounts for the 76px view-only banner when launched without admin rights)
    let shield_cy = if is_admin { 0.215_f32 } else { 0.320_f32 };
    let text_cy = if is_admin { 0.375_f32 } else { 0.485_f32 };

    const SUB: [f32; 3] = [-0.32, 0.0, 0.32];
    let page_dot_mult = if is_overview { 1.0_f32 } else { 0.48_f32 };

    for r in 0..rows {
        let cy = (offset_y + r * pitch + pitch / 2) as f32;
        let ny_map = (cy - origin_y) / map_h;
        if ny_map < -0.02 || ny_map > 1.02 {
            continue;
        }
        let ny_stage = cy / hf;
        let top_fade = ((ny_stage - 0.10) / 0.14).clamp(0.0, 1.0);
        let bot_fade = ((0.99 - ny_stage) / 0.15).clamp(0.0, 1.0);
        let vy = top_fade * bot_fade;
        let vy = vy * vy * (3.0 - 2.0 * vy);
        if vy <= 0.01 {
            continue;
        }

        for c in 0..cols {
            let cx = (offset_x + c * pitch + pitch / 2) as f32;
            let nx_map = (cx - origin_x) / map_w;
            if nx_map < -0.02 || nx_map > 1.02 {
                continue;
            }

            let mut hits = 0u32;
            for &sy in &SUB {
                let ty = 1.0 - ((cy + sy * pitch_f - origin_y) / map_h);
                if !(0.0..=1.0).contains(&ty) {
                    continue;
                }
                let lat = inv_miller_lat(my_min + ty * (my_max - my_min));
                for &sx in &SUB {
                    let tx = (cx + sx * pitch_f - origin_x) / map_w;
                    if !(0.0..=1.0).contains(&tx) {
                        continue;
                    }
                    let lon = lon_min + tx * (lon_max - lon_min);
                    if is_land(lon, lat) {
                        hits += 1;
                    }
                }
            }
            if hits < 2 {
                continue;
            }
            let land_cov = (hits as f32) / 9.0;

            let nx_stage = cx / wf;
            let side_fade = (nx_stage / 0.09).min((1.0 - nx_stage) / 0.09).clamp(0.0, 1.0);
            let side_fade = side_fade * side_fade * (3.0 - 2.0 * side_fade);
            let vig = vy * side_fade;
            if vig <= 0.015 {
                continue;
            }

            // Soft focal boost behind the hero shield
            let gx = (nx_stage - 0.50) / 0.44;
            let gy = (ny_stage - shield_cy) / 0.42;
            let center_lift = (-0.85 * (gx * gx + gy * gy)).exp();

            // Natural optical reading pocket: softly dim dots right behind hero title & subtitle
            // (or subpage headers) so typography separates cleanly with zero visual clash.
            let text_atten = if is_overview {
                let tx = (nx_stage - 0.50) / 0.36;
                let ty = (ny_stage - text_cy) / 0.088;
                let pocket = (-0.95 * (tx * tx + ty * ty)).exp();
                1.0 - 0.88 * pocket
            } else {
                let ty = ((ny_stage - 0.14) / 0.12).clamp(0.0, 1.0);
                0.28 + 0.72 * ty * ty * (3.0 - 2.0 * ty)
            };

            let dot_r = base_radius * (0.72 + 0.28 * land_cov);
            let alpha_max = (0.135 + 0.105 * center_lift)
                * (0.45 + 0.55 * land_cov)
                * vig
                * page_dot_mult
                * text_atten;

            let r_outer = dot_r + 0.75;
            let x0 = ((cx - r_outer).floor() as i32).max(0);
            let x1 = ((cx + r_outer).ceil() as i32).min(w as i32 - 1);
            let y0 = ((cy - r_outer).floor() as i32).max(0);
            let y1 = ((cy + r_outer).ceil() as i32).min(h as i32 - 1);

            for py in y0..=y1 {
                let dy = (py as f32 + 0.5) - cy;
                let row_idx = (py as usize) * (w as usize);
                for px in x0..=x1 {
                    let dx = (px as f32 + 0.5) - cx;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let cov = (dot_r + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.001 {
                        let smooth = cov * cov * (3.0 - 2.0 * cov);
                        let a = (smooth * alpha_max).clamp(0.0, 1.0);
                        let idx = row_idx + (px as usize);
                        if a > dot_alpha[idx] {
                            dot_alpha[idx] = a;
                        }
                    }
                }
            }
        }
    }

    // 2. Render continuous exponential Gaussian blooms + dots + IGN 1-LSB dithering into opaque buffer
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let pixels = buffer.make_mut_slice();

    let inv_w = 1.0 / wf;
    let inv_h = 1.0 / hf;
    let glow_mult = if is_overview { 1.0_f32 } else { 0.62_f32 };

    // Precompute vertical Gaussian terms per row for blazing-fast (<3 ms) rendering
    for py in 0..h {
        let ny = (py as f32 + 0.5) * inv_h;
        let row_idx = (py as usize) * (w as usize);

        // Hero wide atmospheric bloom (centered gently around shield)
        let dy_hero = (ny - shield_cy) / 0.32;
        let ey_hero = (-0.5 * dy_hero * dy_hero).exp();

        // Focused shield emerald halo (seamless Gaussian, zero hard bounding box!)
        let dy_core = (ny - shield_cy) / 0.155;
        let ey_core = (-0.5 * dy_core * dy_core).exp();

        // Bottom-right subtle teal counterbalance (wide exponential tail -> zero circular ring cutoff!)
        let dy_corner = (ny - 0.98) / 0.34;
        let ey_corner = (-0.5 * dy_corner * dy_corner).exp();

        // Soft dark reading cushion behind hero title + subtitle
        let dy_scrim = (ny - text_cy) / 0.082;
        let ey_scrim = if is_overview {
            (-0.5 * dy_scrim * dy_scrim).exp()
        } else {
            0.0
        };

        for px in 0..w {
            let nx = (px as f32 + 0.5) * inv_w;
            let idx = row_idx + (px as usize);

            // Base obsidian #060606
            let mut r = 6.0_f32;
            let mut g = 6.0_f32;
            let mut b = 6.0_f32;

            if protection_on {
                let dx_hero = (nx - 0.50) / 0.36;
                let g_hero = ey_hero * (-0.5 * dx_hero * dx_hero).exp() * glow_mult;

                let dx_core = (nx - 0.50) / 0.16;
                let g_core = if is_overview {
                    ey_core * (-0.5 * dx_core * dx_core).exp()
                } else {
                    0.0
                };

                let dx_corner = (nx - 0.96) / 0.32;
                let g_corner = ey_corner * (-0.5 * dx_corner * dx_corner).exp() * glow_mult;

                // Additive smooth natural emerald (#10B981 / #34D399) + deep teal (#0D9488)
                r += 2.8 * g_hero + 6.5 * g_core + 1.5 * g_corner;
                g += 33.0 * g_hero + 42.0 * g_core + 17.5 * g_corner;
                b += 24.0 * g_hero + 31.0 * g_core + 16.5 * g_corner;
            } else {
                // Calm obsidian-silver atmospheric whisper when paused/uninstalled
                let dx_hero = (nx - 0.50) / 0.36;
                let g_hero = ey_hero * (-0.5 * dx_hero * dx_hero).exp() * glow_mult;
                let dx_core = (nx - 0.50) / 0.16;
                let g_core = if is_overview {
                    ey_core * (-0.5 * dx_core * dx_core).exp()
                } else {
                    0.0
                };
                r += 11.0 * g_hero + 14.0 * g_core;
                g += 10.5 * g_hero + 12.0 * g_core;
                b += 9.5 * g_hero + 9.0 * g_core;
            }

            // Subtle dark obsidian cushion directly behind hero subtitle so text pops crisply
            if ey_scrim > 0.005 {
                let dx_scrim = (nx - 0.50) / 0.36;
                let scrim = ey_scrim * (-0.5 * dx_scrim * dx_scrim).exp() * 0.60;
                let keep = 1.0 - scrim;
                r = 6.0 * scrim + r * keep;
                g = 6.0 * scrim + g * keep;
                b = 6.0 * scrim + b * keep;
            }

            // Composite crisp neutral-silver halftone micro-dot on top
            let da = dot_alpha[idx];
            if da > 0.0005 {
                let inv = 1.0 - da;
                r = r * inv + 216.0 * da;
                g = g * inv + 232.0 * da;
                b = b * inv + 225.0 * da;
            }

            // IGN 1-LSB dithering eliminates all 8-bit concentric banding on dark surfaces
            let d = ign_dither(px, py);
            pixels[idx] = Rgba8Pixel {
                r: (r + d).clamp(0.0, 255.0).round() as u8,
                g: (g + d).clamp(0.0, 255.0).round() as u8,
                b: (b + d).clamp(0.0, 255.0).round() as u8,
                a: 255,
            };
        }
    }

    Image::from_rgba8(buffer)
}
