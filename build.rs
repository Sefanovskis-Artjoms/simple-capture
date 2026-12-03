//! Embed `assets/icon.png` as the Windows .exe / Explorer icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = out_dir.join("icon.ico");
    let rc_path = out_dir.join("app.rc");

    let src = image::open("assets/icon.png")
        .expect("assets/icon.png")
        .into_rgba8();

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16u32, 24, 32, 48, 64, 128, 256] {
        let resized =
            image::imageops::resize(&src, size, size, image::imageops::FilterType::Lanczos3);
        let icon_image = ico::IconImage::from_rgba_data(size, size, resized.into_raw());
        dir.add_entry(ico::IconDirEntry::encode(&icon_image).expect("encode ico entry"));
    }
    let file = std::fs::File::create(&ico_path).expect("create icon.ico");
    dir.write(file).expect("write icon.ico");

    // rc paths: use forward slashes so the resource compiler accepts them.
    let ico_for_rc = ico_path.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc_path, format!("1 ICON \"{ico_for_rc}\"\n")).expect("write app.rc");

    embed_resource::compile(&rc_path, embed_resource::NONE)
        .manifest_optional()
        .expect("embed Windows icon resource");
}
