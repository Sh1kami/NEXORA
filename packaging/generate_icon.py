"""Create the NEXORA Rose Sunset design-beta identity and installer art.

Development-only regeneration: python -m pip install Pillow; python packaging/generate_icon.py.
The application and installer consume checked-in assets; no runtime image dependencies.
The public site remains on its independent, released logo unless --website-brand is explicit.
"""
from __future__ import annotations
from pathlib import Path
import argparse
from PIL import Image, ImageDraw, ImageFont, ImageEnhance, ImageOps

ROOT = Path(__file__).resolve().parent
PROJECT = ROOT.parent
BRAND = PROJECT / 'assets' / 'brand'
# The original two pillars and diagonal ribbon remain recognizable. The
# pointed pillar tips echo the reference fox ears, not an unrelated mascot.
# Rose ivory against a nearly black cherry tile stays distinct at 16 px.
COLORS = {
    'tile': ('#492036', '#190f20'),
    'left': ('#fff3f7', '#e6a1c0'),
    'right': ('#ffc5de', '#d45a99'),
    'ribbon': ('#fff6f7', '#f293c4'),
    'facet': ('#ffe1ed', '#de83b0'),
}
PARTS = [
    ('left', [(13,8),(25,15),(24,49.5),(13,49.5)]),
    ('right', [(40,15),(51,8),(51,47),(40,52)]),
    ('ribbon', [(13,17),(24,12),(51,47),(40,52)]),
    ('facet', [(24,12),(51,47),(48,48.5),(21.4,13.2)]),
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
    edge=Image.new('RGBA',(w,w));ImageDraw.Draw(edge).rounded_rectangle((1*s,1*s,63*s,63*s),17*s,outline=(255,173,210,148),width=max(1,round(.65*s)));out.alpha_composite(edge)
    for name,points in PARTS:
        mask=Image.new('L',(w,w));ImageDraw.Draw(mask).polygon([(round(x*s),round(y*s)) for x,y in points],fill=255)
        # Shared optical gradient keeps the layered N coherent.
        layer=gradient_image(w,*COLORS[name]);layer.putalpha(mask);out.alpha_composite(layer)
    return out.resize((size,size),Image.Resampling.LANCZOS)

def svg():
    definitions='\n'.join(f'<linearGradient id="{name}" x1="0" y1="0" x2="30" y2="77" gradientUnits="userSpaceOnUse"><stop stop-color="{first}"/><stop offset="1" stop-color="{last}"/></linearGradient>' for name,(first,last) in COLORS.items())
    polygons='\n'.join(f'<polygon points="{" ".join(f"{x},{y}" for x,y in points)}" fill="url(#{name})"/>' for name,points in PARTS)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64" fill="none">
<title>NEXORA — Signature N</title>
<defs>{definitions}</defs>
<rect x="1" y="1" width="62" height="62" rx="17" fill="url(#tile)" stroke="#ffadd2" stroke-opacity=".58" stroke-width=".65"/>
{polygons}
</svg>\n'''

def installer_brand(icon, scene_path):
    """Tall native Inno welcome/finish illustration, no simulated UI."""
    w,h=492,942
    im=Image.new('RGBA',(w,h));px=im.load()
    for y in range(h):
        for x in range(w):
            d=((x-246)/410)**2+((y-220)/650)**2
            glow=max(0,1-d)
            px[x,y]=(round(24+29*glow),round(12+10*glow),round(26+12*glow),255)

    # This exact local raster is the owner's original Rose Sunset artwork,
    # already used on the site. An editorial crop retains the fox and car,
    # never a screenshot or a painted fake installer.
    with Image.open(scene_path) as original:
        scene=ImageOps.fit(original.convert('RGB'),(w,500),method=Image.Resampling.LANCZOS,centering=(.39,.58))
    scene=ImageEnhance.Brightness(scene).enhance(.87).convert('RGBA')
    alpha=Image.new('L',(w,500));a=alpha.load()
    def feather(t):
        t=max(0,min(1,t))
        return t*t*(3-2*t)
    for y in range(500):
        vertical=feather(y/155)*feather((499-y)/144)
        for x in range(w):
            horiz=feather(x/45)*feather((w-1-x)/45)
            a[x,y]=round(255*vertical*horiz)
    scene.putalpha(alpha)
    im.alpha_composite(scene,(0,345))

    draw=ImageDraw.Draw(im)
    icon=icon.resize((154,154),Image.Resampling.LANCZOS)
    im.alpha_composite(icon,((w-154)//2,92))
    font_file=PROJECT/'assets'/'fonts'/'Inter.ttf'
    def wordmark(text, font_size, y, tracking, color):
        font=ImageFont.truetype(str(font_file),font_size)
        lengths=[draw.textlength(ch,font=font) for ch in text]
        x=(w-sum(lengths)-tracking*(len(text)-1))/2
        for ch,advance in zip(text,lengths):
            draw.text((x,y),ch,font=font,fill=color,anchor='lm')
            x+=advance+tracking
    wordmark('NEXORA',50,280,5,(255,239,248,255))
    draw.text((w/2,331),'Every step counts.',font=ImageFont.truetype(str(font_file),21),fill=(241,199,221),anchor='mm')
    wordmark('WINDOWS x64',20,870,2,(236,197,218,255))
    return im.convert('RGB')

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--website-brand',action='store_true',help='Explicitly regenerate the separate website mark assets')
    args=parser.parse_args()
    BRAND.mkdir(parents=True,exist_ok=True)
    (BRAND/'nexora-mark.svg').write_text(svg(),encoding='utf-8')
    master=render(512)
    master.save(BRAND/'nexora-mark.png',optimize=True)
    (ROOT/'nexora.rgba').write_bytes(render(48).tobytes())
    render(256).save(ROOT/'nexora.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
    render(160).save(ROOT/'wizard-mark.png',optimize=True)
    installer_brand(master, ROOT/'installer-scene.webp').save(ROOT/'wizard-brand.png',optimize=True)
    if args.website_brand:
        website=PROJECT/'website'/'public'
        render(128).save(website/'brand.png',optimize=True)
        (website/'nexora-mark.svg').write_text(svg(),encoding='utf-8')

if __name__=='__main__': main()
