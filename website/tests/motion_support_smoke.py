"""Browser regression: real local website; external service fixtures only.

Run after npm run build: NEXORA_CHROMIUM_EXECUTABLE=/path/chromium python tests/motion_support_smoke.py
"""
import os
import subprocess
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright
from browser_smoke import ROOT, BASE, install_test_routes, json_response


def check_motion(browser):
    context = browser.new_context(viewport={"width": 1440,"height": 960},locale="ru-RU",reduced_motion="no-preference")
    install_test_routes(context)
    page=context.new_page()
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    try:
        page.goto(BASE,wait_until="networkidle")
        expect(page.locator("html")).to_have_attribute("data-motion","enhanced")
        assert page.evaluate("matchMedia('(min-width:900px) and (hover:hover) and (pointer:fine)').matches")
        button=page.locator(".hero-actions .primary")
        button.hover()
        expect(button).to_have_attribute("data-pointing","true")
        assert button.evaluate("(node)=>node.style.getPropertyValue('--pointer-x').endsWith('%')")
        assert button.evaluate("(node)=>Number(getComputedStyle(node).transitionDuration.split(',')[0].trim().replace('s',''))>0")
        demo=page.get_by_role("navigation",name="Разделы сайта").get_by_role("link",name="Возможности")
        demo.click()
        expect(demo).to_have_attribute("aria-current","location")
        expect(page.locator(".product-stage")).to_have_attribute("data-reveal-state","visible")
        assert page.locator("html").evaluate("(node)=>Number(node.style.getPropertyValue('--scroll-progress'))>0")
        menu=page.locator(".demo-menu")
        before=menu.evaluate("""(node)=>getComputedStyle(node,'::before').transform""")
        page.get_by_role("tab",name="Финансы").click()
        expect(page.get_by_role("tab",name="Финансы")).to_have_attribute("aria-selected","true")
        page.wait_for_function("(before)=>getComputedStyle(document.querySelector('.demo-menu'),'::before').transform!==before",arg=before)
        expect(page.get_by_role("heading",name="Вся экономика на ладони.")).to_be_visible()
        page.emulate_media(reduced_motion="reduce")
        expect(page.locator("html")).to_have_attribute("data-motion","still")
        assert page.locator('[data-reveal-state="waiting"]').count()==0
        assert page.locator("html").evaluate("(node)=>getComputedStyle(node).scrollBehavior")=="auto"
        assert page.locator(".hero h1").evaluate("(node)=>getComputedStyle(node).animationName")=="none"
        assert not errors,errors
        print("PASS: desktop pointer sheen, sticky active navigation, progress, scroll reveal, animated gallery, live reduced-motion toggle")
    finally:
        context.close()


def check_touch(browser):
    context=browser.new_context(viewport={"width":390,"height":844},device_scale_factor=1,is_mobile=True,has_touch=True,locale="ru-RU")
    install_test_routes(context)
    page=context.new_page()
    try:
        page.goto(BASE,wait_until="networkidle")
        assert not page.evaluate("matchMedia('(hover:hover) and (pointer:fine)').matches")
        assert page.locator(".lg-host").count()==0
        assert page.locator("body").evaluate("(node)=>node.scrollWidth<=innerWidth+1")
        language=page.locator(".site-language")
        language.get_by_role("button",name="UA — Українська").tap()
        expect(page.locator('html')).to_have_attribute('lang','uk')
        assert page.locator("body").evaluate("(node)=>node.scrollWidth<=innerWidth+1")
        language.get_by_role("button",name="RU — Русский").tap()
        page.get_by_role("button",name="Открыть меню").tap()
        expect(page.get_by_role("navigation",name="Разделы сайта")).to_be_visible()
        page.get_by_role("navigation",name="Разделы сайта").get_by_role("link",name="Поддержка").tap()
        expect(page.get_by_role("navigation",name="Разделы сайта")).not_to_be_visible()
        expect(page.locator("#supporters .support-ways")).to_be_visible()
        assert page.locator("[data-pointing=true]").count()==0
        assert page.locator("body").evaluate("(node)=>node.scrollWidth<=innerWidth+1")
        print("PASS: touch mobile menu, support section, no pointer effects or horizontal overflow")
    finally:
        context.close()


def check_provider_links(browser):
    context=browser.new_context(viewport={"width":1280,"height":900},locale="ru-RU",reduced_motion="reduce")
    install_test_routes(context)
    # Only attribute assertions; never navigate to a real provider or checkout.
    context.route("https://nexora-ai.nexora-shikami.workers.dev/supporters?**",lambda route:
        json_response(route,{"configured":True,"count":0,"leaders":[],"recent":[],"providers":[
            "unknown-string",
            {"id":"wayforpay","label":"Fake","url":"https://secure.wayforpay.com.evil.invalid/donate/test"},
            {"id":"wayforpay","label":"WayForPay","url":"https://secure.wayforpay.com/donate/fixture_123"},
            {"id":"wayforpay","label":"duplicate","url":"https://secure.wayforpay.com/donate/other"},
            {"id":"kofi","label":"Fake","url":"https://ko-fi.com/fixture?redirect=example.invalid"},
            {"id":"kofi","label":"Fake","url":"https://ko-fi.com/fixture#"},
            {"id":"kofi","label":"Ko-fi","url":"https://ko-fi.com/fixture-test"},
            {"id":"mono-jar","label":"monobank Банка","url":"https://send.monobank.ua/jar/AbC123"},
            {"id":"donatello","label":"Donatello","url":"https://donatello.to/RULES"},
            {"id":"donatello","label":"Donatello","url":"https://donatello.to/fixture"},
            {"id":"crypto","label":"Crypto","url":"https://example.invalid/wallet"},
            {"id":"other","label":"Other","url":"https://example.invalid/"},
        ]}))
    page=context.new_page()
    try:
        page.goto(BASE,wait_until="networkidle")
        support=page.locator("#supporters")
        expect(support.get_by_role("link",name="Поддержать через WayForPay")).to_have_attribute("href","https://secure.wayforpay.com/donate/fixture_123")
        expect(support.get_by_role("link",name="Поддержать через Ko-fi")).to_have_attribute("href","https://ko-fi.com/fixture-test")
        expect(support.get_by_role("link",name="Поддержать через monobank Банка")).to_have_attribute("href","https://send.monobank.ua/jar/AbC123")
        expect(support.locator(".provider-buttons a.primary")).to_have_count(4)
        expect(support.locator(".method-status").filter(has_text="Donatello")).to_contain_text("Доступно")
        expect(support.locator(".provider-buttons a.primary").first).to_have_attribute("href","https://donatello.to/fixture")
        assert support.locator(".provider-buttons a[href*='RULES']").count()==0
        expect(support.locator(".method-status").filter(has_text="Ko-fi")).to_contain_text("Доступно")
        expect(support.get_by_role("button",name="Поддержать деньгами")).to_have_count(0)
        assert support.locator(".provider-buttons a[href*='evil.invalid']").count()==0
        assert support.locator(".provider-buttons a[href*='redirect=']").count()==0
        assert support.locator(".provider-buttons a.primary").first.get_attribute("rel")=="noopener noreferrer"
        print("PASS: configured official-only hosted links; duplicate, fake host, query and fragment links rejected")
    finally:
        context.close()


def main():
    proc=subprocess.Popen(["npm","run","preview","--","--host","127.0.0.1","--port","4188","--strictPort"],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.STDOUT)
    try:
        for _ in range(100):
            try:
                if urllib.request.urlopen(BASE,timeout=1).status==200:break
            except OSError:pass
            time.sleep(.2)
        else:raise RuntimeError("preview server did not start")
        with sync_playwright() as pw:
            binary=os.environ.get("NEXORA_CHROMIUM_EXECUTABLE")
            kwargs={"executable_path":binary,"args":["--no-sandbox","--disable-gpu","--disable-dev-shm-usage"]} if binary else {}
            browser=pw.chromium.launch(**kwargs)
            try:
                check_motion(browser)
                check_touch(browser)
                check_provider_links(browser)
            finally:browser.close()
    finally:
        proc.terminate()
        try:proc.wait(timeout=8)
        except subprocess.TimeoutExpired:proc.kill()


if __name__=="__main__":
    main()
