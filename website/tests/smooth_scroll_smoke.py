"""Chromium regression for the real built NEXORA site's desktop wheel easing.

Run after npm run build. External data responses are fixtures, but scrolling is
performed by the actual browser. No real donation or external navigation.
"""
import os
import subprocess
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright
from browser_smoke import ROOT, BASE, install_test_routes


def wheel(page, delta=500, selector='body', **options):
    return page.locator(selector).evaluate("""(node,init)=>{
        const event=new WheelEvent('wheel',{bubbles:true,composed:true,cancelable:true,deltaY:init.delta,...init});
        node.dispatchEvent(event);return event.defaultPrevented;
    }""", {'delta':delta, **options})


def jump(page, y):
    page.evaluate('(y)=>window.scrollTo({top:y,behavior:"instant"})', y)
    page.wait_for_timeout(150)


def y(page):
    return page.evaluate('scrollY')


def near(page, goal, threshold=3):
    page.wait_for_function('({goal,threshold})=>Math.abs(scrollY-goal)<=threshold',arg={'goal':goal,'threshold':threshold})


def desktop(browser):
    context=browser.new_context(viewport={'width':1440,'height':900},locale='ru-RU',reduced_motion='no-preference')
    install_test_routes(context)
    page=context.new_page();errors=[]
    page.on('pageerror',lambda error:errors.append(str(error)))
    try:
        page.goto(BASE,wait_until='networkidle')
        assert page.evaluate("matchMedia('(hover:hover) and (pointer:fine)').matches")
        assert page.locator('html').evaluate('(node)=>getComputedStyle(node).scrollBehavior')=='smooth'
        jump(page,0)
        page.evaluate("""()=>{
            window.wheelTrace=[];const now=performance.now();
            window.addEventListener('scroll',()=>wheelTrace.push([Math.round(performance.now()-now),scrollY]),{passive:true});
        }""")
        page.mouse.move(100,430)
        page.mouse.wheel(0,640)
        near(page,640)
        page.wait_for_timeout(800)
        trace=page.evaluate('window.wheelTrace')
        positions=[p[1] for p in trace]
        assert len(set(positions))>=4,trace
        assert all(a<=b for a,b in zip(positions,positions[1:])),trace
        assert 0<positions[0]<640 and abs(positions[-1]-640)<=2,trace
        assert trace[-1][0]-trace[0][0]>=120,trace
        print(f'PASS: trusted wheel, {len(positions)} distinct-frame samples, first Y={positions[0]}, final Y={positions[-1]}, {trace[-1][0]-trace[0][0]} ms',flush=True)

        # A new wheel gesture reverses promptly, rather than completing the old glide.
        jump(page,1000)
        assert wheel(page,700)
        page.wait_for_function('scrollY>1050 && scrollY<1650')
        before=page.evaluate("""()=>{
            const before=scrollY;
            document.body.dispatchEvent(new WheelEvent('wheel',{bubbles:true,cancelable:true,deltaY:-300}));
            return before;
        }""")
        near(page,before-300,3)
        page.wait_for_timeout(650)
        assert abs(y(page)-(before-300))<=3,(before,y(page))
        print('PASS: reverse input cancels old target and settles in the new direction',flush=True)

        # Direction, keyboard and zoom wheel modifiers are delegated to the browser.
        assert not wheel(page,200,ctrlKey=True)
        assert not wheel(page,200,metaKey=True)
        assert not wheel(page,200,shiftKey=True)
        assert not wheel(page,200,altKey=True)
        assert not wheel(page,5,deltaX=150)
        assert not wheel(page,0,deltaX=150)
        jump(page,900)
        assert wheel(page,500)
        page.keyboard.press('Home')
        near(page,0,3)
        page.wait_for_timeout(750)
        assert y(page)<3
        print('PASS: wheel modifiers and native keyboard scrolling are not hijacked',flush=True)

        # Native nested scrolling, inputs and editable nodes. Test-only DOM probes.
        page.evaluate("""()=>{
            const box=document.createElement('div');box.id='wheel-fixture';
            Object.assign(box.style,{position:'fixed',zIndex:'99999',left:'15px',top:'180px',width:'160px',height:'170px',overflowY:'auto',background:'white'});
            box.innerHTML='<div style="height:700px"><input id="wheel-input" type="number" value="1"><div id="wheel-edit" contenteditable>Text</div></div>';
            document.body.append(box);
        }""")
        assert not wheel(page,250,'#wheel-fixture')
        assert not wheel(page,250,'#wheel-input')
        assert not wheel(page,250,'#wheel-edit')
        page.mouse.move(70,300)
        page.mouse.wheel(0,320)
        page.wait_for_function("document.querySelector('#wheel-fixture').scrollTop>150")
        assert y(page)<3
        page.locator('#wheel-fixture').evaluate('(node)=>node.remove()')
        print('PASS: native nested overflow, forms and editable wheel targets',flush=True)

        # Anchor links preserve the existing CSS smooth path and gallery focus.
        assert wheel(page,600)
        nav=page.get_by_role('navigation',name='Разделы сайта')
        demo=nav.get_by_role('link',name='Возможности')
        demo.click()
        expect(demo).to_have_attribute('aria-current','location')
        page.wait_for_function("location.hash==='#demo' && Math.abs(document.querySelector('#demo').getBoundingClientRect().top-93)<5")
        page.wait_for_timeout(900)
        assert abs(page.locator('#demo').evaluate('(node)=>node.getBoundingClientRect().top')-93)<5
        page.get_by_role('tab',name='Мини-меню').click()
        zoom=page.get_by_role('button',name='Увеличить снимок: Мини-меню')
        zoom.click()
        dialog=page.get_by_role('dialog')
        expect(dialog).to_be_visible()
        assert not wheel(page,400,'dialog')
        page.keyboard.press('Escape')
        expect(dialog).not_to_be_visible()
        expect(zoom).to_be_focused()
        print('PASS: anchor navigation, sticky active links, screenshot modal and restored focus',flush=True)

        # Preference switches immediately stop an already moving wheel animation.
        jump(page,500)
        start=y(page)
        assert wheel(page,800)
        page.wait_for_function('(start)=>scrollY>start+10',arg=start)
        page.emulate_media(reduced_motion='reduce')
        expect(page.locator('html')).to_have_attribute('data-motion','still')
        page.wait_for_timeout(180)
        stopped=y(page)
        page.wait_for_timeout(650)
        assert abs(y(page)-stopped)<=2
        assert stopped<=start+802
        assert not wheel(page,500)
        assert page.locator('html').evaluate('(node)=>getComputedStyle(node).scrollBehavior')=='auto'
        page.emulate_media(reduced_motion='no-preference')
        expect(page.locator('html')).to_have_attribute('data-motion','enhanced')
        assert wheel(page,200)
        near(page,stopped+200,3)
        print('PASS: live reduced-motion cancels inertia and returns native wheel',flush=True)
        assert not errors,errors
    finally:
        context.close()


def touch(browser):
    context=browser.new_context(viewport={'width':390,'height':844},device_scale_factor=1,is_mobile=True,has_touch=True,locale='ru-RU')
    install_test_routes(context)
    page=context.new_page()
    try:
        page.goto(BASE,wait_until='networkidle')
        assert not page.evaluate("matchMedia('(hover:hover) and (pointer:fine)').matches")
        assert not wheel(page,500)
        # Actual touch swipe through Chromium input, not a synthetic DOM event.
        session=context.new_cdp_session(page)
        session.send('Input.dispatchTouchEvent',{'type':'touchStart','touchPoints':[{'x':190,'y':720}]})
        for point in [670,610,550,490,430,370]:
            session.send('Input.dispatchTouchEvent',{'type':'touchMove','touchPoints':[{'x':190,'y':point}]})
            page.wait_for_timeout(25)
        session.send('Input.dispatchTouchEvent',{'type':'touchEnd','touchPoints':[]})
        page.wait_for_function('scrollY>150')
        assert page.locator('body').evaluate('(node)=>node.scrollWidth<=innerWidth+1')
        print('PASS: native touch swipe, no smoothing wheel interception on mobile',flush=True)
    finally:
        context.close()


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
                desktop(browser)
                touch(browser)
            finally:browser.close()
    finally:
        proc.terminate()
        try:proc.wait(timeout=8)
        except subprocess.TimeoutExpired:proc.kill()


if __name__=='__main__':
    main()
