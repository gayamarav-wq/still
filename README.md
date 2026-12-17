# Still

A portable offline photo viewer for x64 Windows 10 and 11. Run StillViewer.exe, drop a file onto the window, or pass a quoted image path as the first argument.

## Open with

Keep StillViewer.exe in a stable location. In Explorer, right-click a photo and choose **Open with → Choose another app**. Browse to StillViewer.exe and select **Just once** or clear the checkbox for always using this app. Windows lets you set a default separately for each extension.

## Controls

- Ctrl+O opens the file picker. Left and Right cycle through the folder in Windows natural order.
- Ctrl+0 fits the image. Ctrl+1 or the percentage button shows one image pixel per physical display pixel.
- Scroll over an image to zoom. Drag to pan. Rotate turns the view clockwise until you leave the file.
- Drag the header to move the window or double-click it to maximize and restore. Hover over the bottom center of the image area to show the floating toolbar. Move away to hide it.
- F11 toggles fullscreen. Esc exits fullscreen. Move the pointer or press Tab to restore controls.
- The top-right menu opens image details.

JPEG, PNG, WebP, BMP, TIFF and GIF are supported. GIFs loop. Other multiframe formats show the first image. EXIF orientation is applied through the image decoder. The viewer never writes the photo.

## Build

Install stable Rust for x86_64-pc-windows-msvc and the Visual Studio C++ build tools with a Windows SDK. Run `cargo build --release --locked` from this folder. The executable is in `target/release`.

The egui interface uses eframe's OpenGL renderer, physical pixel scaling and AccessKit. It needs a working OpenGL graphics driver. Windows supplies the native file dialog and title bar. A single background worker decodes the latest selection, drops stale results and retains only the current image or animation. Decoded frames are capped at 192 MiB, 2,000 frames and 16,384 pixels per side, subject to the GPU limit. Temporary decoder buffers and graphics memory are additional.

## Checks

Run `cargo fmt --check` and `cargo clippy`. For the mixed-format test, install Python with Pillow and run these commands in PowerShell. The generator writes test files under target/mixed.

```powershell
python fixtures.py
$env:STILL_FIXTURES = 'target/mixed'
cargo test
```

