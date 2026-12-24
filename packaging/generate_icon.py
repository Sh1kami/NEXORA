"""Create NEXORA's vector identity and matching Windows, installer and web assets.

Development-only regeneration: python -m pip install Pillow; python packaging/generate_icon.py.
The application and installer consume the checked-in assets; no runtime image dependencies.
"""
from __future__ import annotations
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent
PROJECT = ROOT.parent
BRAND = PROJECT / 'assets' / 'brand'
# An interlocked hexagonal nexus: opposing ribbons, two faceted bonds, and a
# central aperture. An original emblem, not a stylized typeface letter.
COLORS = {
    'tile': ('#26253c', '#101322'),
    'upper': ('#edf3ff', '#8a78ef'),
    'lower': ('#b8b8ff', '#5960d9'),
    'fold_top': ('#a9b5ff', '#6761e7'),
    'fold_bottom': ('#c8beff', '#7671eb'),
}
PARTS = [
    ('upper', [(32,8),(53,20),(43,26),(32,20),(21,26.4),(21,37.4),(11,43),(11,20)]),
    ('lower', [(32,56),(11,44),(21,38),(32,44),(43,37.6),(43,26.6),(53,21),(53,44)]),
    ('fold_top', [(21,26.4),(32,20),(43,26),(32,32),(26.5,28.8),(26.5,34.1),(21,37.4)]),
    ('fold_bottom', [(43,37.6),(32,44),(21,38),(32,32),(37.5,35.2),(37.5,29.9),(43,26.6)]),
]

def gradient_hex(color):
    return tuple(int(color[i:i+2],16) for i in (1,3,5))

def gradient_image(size, first, last):
    start,end = gradient_hex(first),gradient_hex(last)
    im = Image.new('RGBA',(size,size)); pixels=im.load()
    for y in range(size):
        for x in range(size):
            t=(x*.28+y*.72)/max(1,size-1)
            pixels[x,y]=tuple(round(a+(b-a)*t) for a,b in zip(start,end))+(255,)
    return im

def render(size):
    # 256 px working image produces consistent antialiasing even at 16 px.
    w=max(256,size*2); s=w/64
    out=Image.new('RGBA',(w,w))
    mask=Image.new('L',(w,w)); ImageDraw.Draw(mask).rounded_rectangle((1*s,1*s,63*s,63*s),17*s,fill=255)
    tile=gradient_image(w,*COLORS['tile']); tile.putalpha(mask); out.alpha_composite(tile)
    edge=Image.new('RGBA',(w,w));ImageDraw.Draw(edge).rounded_rectangle((1*s,1*s,63*s,63*s),17*s,outline=(172,177,255,120),width=max(1,round(.65*s)));out.alpha_composite(edge)
    for name,points in PARTS:
        mask=Image.new('L',(w,w));ImageDraw.Draw(mask).polygon([(round(x*s),round(y*s)) for x,y in points],fill=255)
        # A local gradient follows each faceted ribbon instead of painting
        # pure white at the same point on every segment.
        layer=gradient_image(w,*COLORS[name]);layer.putalpha(mask);out.alpha_composite(layer)
    return out.resize((size,size),Image.Resampling.LANCZOS)

def svg():
    definitions='\n'.join(f'<linearGradient id="{name}" x1="0" y1="0" x2="30" y2="77" gradientUnits="userSpaceOnUse"><stop stop-color="{first}"/><stop offset="1" stop-color="{last}"/></linearGradient>' for name,(first,last) in COLORS.items())
    polygons='\n'.join(f'<polygon points="{" ".join(f"{x},{y}" for x,y in points)}" fill="url(#{name})"/>' for name,points in PARTS)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64" fill="none">
<title>NEXORA — Nexus</title>
<defs>{definitions}</defs>
<rect x="1" y="1" width="62" height="62" rx="17" fill="url(#tile)" stroke="#a9adf7" stroke-opacity=".47" stroke-width=".65"/>
{polygons}
</svg>\n'''

def installer_brand(icon):
    w,h=492,942
    im=Image.new('RGB',(w,h));px=im.load()
    for y in range(h):
        for x in range(w):
            d=((x-246)/375)**2+((y-210)/570)**2
            glow=max(0,1-d)*.9
            px[x,y]=(round(15+22*glow),round(18+13*glow),round(31+40*glow))
    draw=ImageDraw.Draw(im)
    for inset,alpha in [(34,1),(48,.68),(62,.45)]:
        draw.rounded_rectangle((inset,inset,w-inset,h-inset),radius=48,outline=tuple(round(c*alpha+(1-alpha)*16) for c in (67,64,116)),width=2)
    icon=icon.resize((158,158),Image.Resampling.LANCZOS);im.paste(icon,((w-158)//2,161),icon)
    font_file=PROJECT/'assets'/'fonts'/'Inter.ttf'
    draw.text((w/2,383),'NEXORA',font=ImageFont.truetype(str(font_file),50),fill=(233,232,249),anchor='mm')
    draw.text((w/2,431),'Every step counts.',font=ImageFont.truetype(str(font_file),21),fill=(171,176,210),anchor='mm')
    draw.text((w/2,773),'WINDOWS x64',font=ImageFont.truetype(str(font_file),20),fill=(188,183,241),anchor='mm')
    return im

def main():
    BRAND.mkdir(parents=True,exist_ok=True)
    (BRAND/'nexora-mark.svg').write_text(svg(),encoding='utf-8')
    master=render(512)
    master.save(BRAND/'nexora-mark.png',optimize=True)
    (ROOT/'nexora.rgba').write_bytes(render(48).tobytes())
    render(256).save(ROOT/'nexora.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
    render(160).save(ROOT/'wizard-mark.png',optimize=True)
    installer_brand(master).save(ROOT/'wizard-brand.png',optimize=True)
    render(128).save(PROJECT/'website'/'public'/'brand.png',optimize=True)

if __name__=='__main__': main()
