fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=../../assets/fonts");
    println!("cargo:rerun-if-changed=../../assets/logo-256.png");
    println!("cargo:rerun-if-changed=../../app/ghostdpi.ico");

    slint_build::compile("ui/app.slint").expect("Slint UI compilation failed");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../app/ghostdpi.ico");
        res.set("ProductName", "GhostDPI");
        res.set("FileDescription", "GhostDPI Desktop Control Panel");
        res.set("CompanyName", "Artapa");
        res.set("LegalCopyright", "Copyright (c) 2026 Artapa");
        res.set_manifest(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.0.0.0" processorArchitecture="amd64" name="Artapa.GhostDPI" type="win32"/>
  <description>GhostDPI Desktop Control Panel</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
        );
        res.compile().expect("Windows resource compilation failed");
    }
}
