"""Responsive layout and continuous backdrop checks on the actual built site.

Run after npm run build. Optional NEXORA_WIDE_SCREENSHOTS=/directory captures
real page renders with live external services (no mocked metrics in screenshots).
"""
import os
from pathlib import Path
import subprocess
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright
from browser_smoke import ROOT, BASE, install_test_routes


WIDE=[(2560,1080),(3440,1440),(5120,1440)]


def geometry(page):
    return page.evaluate("""()=>{
        const rect=selector=>{const r=document.querySelector(selector).getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height,right:r.right,bottom:r.bottom}};
        const blocks=[...document.querySelectorAll('main > section > .wrap')].map(node=>node.getBoundingClientRect());
        const gaps=blocks.slice(1).map((rect,index)=>Math.round(rect.top-blocks[index].bottom));
        return {viewport:innerWidth,document:document.documentElement.scrollWidth,gaps,
            hero:rect('.hero-inner'),copy:rect('.hero-copy'),display:rect('.hero-display'),stage:rect('.product-stage'),visual:rect('.demo-visual'),header:rect('.header-content'),
            grid:getComputedStyle(document.querySelector('.hero-inner')).display,
            lang:rect('.site-language'),metrics:rect('.metrics-panel'),
            background:getComputedStyle(document.querySelector('main')).backgroundImage,
            sections:[...document.querySelectorAll('main > section')].map(node=>{const s=getComputedStyle(node);return [s.backgroundColor,s.borderTopColor,s.borderTopWidth]})};
    }""")


def check(browser):
    context=browser.new_context(viewport={'width':1440,'height':960},locale='ru-RU',reduced_motion='reduce')
    install_test_routes(context);page=context.new_page();errors=[]
    page.on('pageerror',lambda error:errors.append(str(error)))
    try:
        page.goto(BASE,wait_until='networkidle')
        baseline=geometry(page)
        assert baseline['grid']=='block' and abs(baseline['hero']['width']-1200)<2,baseline
        assert baseline['display']['y']>baseline['copy']['bottom'],baseline
        assert baseline['document']<=1441,baseline
        assert 60<=min(baseline['gaps']) and max(baseline['gaps'])<=160,baseline
        # 16:9 screens remain in the existing centered layout.
        page.set_viewport_size({'width':1920,'height':1080})
        medium=geometry(page)
        assert medium['grid']=='block' and abs(medium['hero']['width']-1200)<2,medium
        assert 60<=min(medium['gaps']) and max(medium['gaps'])<=190,medium
        for width,height in WIDE:
            page.set_viewport_size({'width':width,'height':height})
            page.wait_for_timeout(200)
            g=geometry(page)
            assert page.evaluate("matchMedia('(min-width:1700px) and (min-aspect-ratio:19/10)').matches")
            assert g['document']<=width+1,g
            assert 60<=min(g['gaps']) and max(g['gaps'])<=172,g
            assert g['grid']=='grid' and g['copy']['right']+24<g['display']['x'],g
            assert g['hero']['width']>=min(1900,width*.65),g
            assert g['display']['width']>=1000,g
            assert g['stage']['width']>1600 and g['visual']['width']>1000,g
            assert abs(g['stage']['x']-g['header']['x'])<2,g
            assert abs(g['metrics']['width']-g['hero']['width'])<2,g
            assert g['lang']['right']<width,g
            assert 'linear-gradient' in g['background'],g
            assert all(bg=='rgba(0, 0, 0, 0)' and (border=='rgba(0, 0, 0, 0)' or border_width=='0px') for bg,border,border_width in g['sections']),g
            if width==3440:
                page.locator('.site-language').get_by_role('button',name='EN — English').click()
                expect(page.locator('html')).to_have_attribute('lang','en')
                assert geometry(page)['document']<=width+1
                page.locator('.site-language').get_by_role('button',name='UA — Українська').click()
                expect(page.locator('html')).to_have_attribute('lang','uk')
                assert geometry(page)['document']<=width+1
                page.locator('.site-language').get_by_role('button',name='RU — Русский').click()
            print(f'PASS: {width}×{height}, wrap={g["hero"]["width"]:.0f}, hero screen={g["display"]["width"]:.0f}, gallery={g["visual"]["width"]:.0f}, gaps={g["gaps"]}, seamless sections and no overflow',flush=True)
        page.set_viewport_size({'width':390,'height':844})
        narrow=geometry(page)
        assert narrow['grid']=='block' and narrow['document']<=391,narrow
        assert abs(narrow['hero']['width']-356)<2,narrow
        assert narrow['display']['y']>narrow['copy']['bottom'],narrow
        assert 50<=min(narrow['gaps']) and max(narrow['gaps'])<=125,narrow
        assert not errors,errors
        print('PASS: original 1440px, 1920×1080 and phone geometry preserved; global locale and overflow checks',flush=True)
    finally:context.close()


def capture(browser,output):
    # Live endpoint responses only, with truthful unavailable states if offline.
    output.mkdir(parents=True,exist_ok=True)
    context=browser.new_context(viewport={'width':2560,'height':1080},locale='ru-RU',reduced_motion='reduce')
    page=context.new_page()
    try:
        page.goto(BASE,wait_until='domcontentloaded')
        page.locator('#hero-heading').wait_for()
        try:page.wait_for_function("()=>!document.querySelector('.metrics-note')?.innerText.includes('Ожидаем')",timeout=10000)
        except Exception:pass
        page.evaluate('document.fonts.ready')
        for width,height in WIDE+[(1440,960)]:
            page.set_viewport_size({'width':width,'height':height})
            page.evaluate("window.scrollTo({top:0,behavior:'instant'})")
            page.wait_for_timeout(500)
            page.locator('.screen-bezel img').evaluate('(node)=>node.decode()')
            page.screenshot(path=output/f'{width}x{height}-hero.png',animations='disabled')
            # Capture actual section transition with cards in view, plus wide gallery.
            if width==3440:
                page.locator('#demo').evaluate("node=>node.scrollIntoView({block:'start',behavior:'instant'})")
                page.get_by_role('tab',name='Финансы',exact=True).click()
                page.locator('.demo-visual img').evaluate('(node)=>node.decode()')
                page.wait_for_timeout(400)
                page.screenshot(path=output/'3440x1440-gallery.png',animations='disabled')
                page.locator('#download').evaluate("node=>node.scrollIntoView({block:'start',behavior:'instant'})")
                page.wait_for_timeout(350)
                page.screenshot(path=output/'3440x1440-download-and-seam.png',animations='disabled')
            print(f'Captured live page screenshot {width}×{height}',flush=True)
    finally:context.close()


def main():
    proc=subprocess.Popen(['npm','run','preview','--','--host','127.0.0.1','--port','4188','--strictPort'],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.STDOUT)
    try:
        for _ in range(100):
            try:
                if urllib.request.urlopen(BASE,timeout=1).status==200:break
            except OSError:pass
            time.sleep(.2)
        else:raise RuntimeError('preview server did not start')
        with sync_playwright() as pw:
            binary=os.environ.get('NEXORA_CHROMIUM_EXECUTABLE')
            kwargs={'executable_path':binary,'args':['--no-sandbox','--disable-gpu','--disable-dev-shm-usage']} if binary else {}
            browser=pw.chromium.launch(**kwargs)
            try:
                check(browser)
                if os.environ.get('NEXORA_WIDE_SCREENSHOTS'):capture(browser,Path(os.environ['NEXORA_WIDE_SCREENSHOTS']))
            finally:browser.close()
    finally:
        proc.terminate()
        try:proc.wait(timeout=8)
        except subprocess.TimeoutExpired:proc.kill()


if __name__=='__main__':main()
