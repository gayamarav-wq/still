from PIL import Image, ImageDraw
from pathlib import Path
p=Path("target/mixed")
p.mkdir(exist_ok=True)
im=Image.new("RGB",(640,480),"#337f99")
ImageDraw.Draw(im).rectangle((0,0,180,300),fill="orange")
ex=Image.Exif()
ex[274]=6
im.save(p/"2.jpg",exif=ex)
for ext in ("webp","bmp","tiff"):im.save(p/("sample."+ext))
im.save(p/"motion.gif",save_all=True,append_images=[Image.new("RGB",im.size,c) for c in ["red","green"]],duration=300,loop=0)
im.putalpha(255)
im.putpixel((0,0),(0,0,0,0))
im.save(p/"10.png")
(p/"bad.jpg").write_bytes(b"broken")
src=Path("C:/Windows/Web/Wallpaper/Windows/img0.jpg")
large=Image.open(src) if src.exists() else im.convert("RGB")
print(src.exists())
large.resize((6000,4000)).save(p/"large.jpg")
