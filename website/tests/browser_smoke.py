"""Browser checks for the built GitHub Pages site; all fixtures are test-only.

From website/: npm ci && npm run build
Then: python -m pip install playwright && python -m playwright install chromium
Run: python tests/browser_smoke.py
Optionally set NEXORA_CHROMIUM_EXECUTABLE for an existing Chromium executable.
"""
from pathlib import Path
import json
import os
import subprocess
import time
import urllib.request

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
BASE = "http://127.0.0.1:4188/NEXORA/"
REPO = "https://github.com/Sh1kami/NEXORA/releases"


def release(tag, prerelease, downloads):
    return {
        "tag_name": tag,
        "prerelease": prerelease,
        "draft": False,
        "html_url": REPO + "/tag/" + tag,
        "assets": [
            {"name": name, "browser_download_url": f"{REPO}/download/{tag}/{name}",
             "download_count": downloads if name in ("Nexora.exe", "Nexora-Setup.exe") else 0}
            for name in ("Nexora-Setup.exe", "Nexora.exe", "SHA256SUMS.txt", "SHA256SUMS.sig", "update-manifest.json")
        ],
    }


def json_response(route, obj, status=200):
    route.fulfill(status=status, content_type="application/json", body=json.dumps(obj),
                  headers={"access-control-allow-origin": "*"})


def install_test_routes(context):
    # Deliberately shuffled release order proves numerical version ordering and correct totals.
    context.route("https://api.github.com/repos/Sh1kami/NEXORA/releases?**", lambda route:
                  json_response(route, [
                      release("v0.6.0-rc.9", True, 10),
                      release("v0.6.0-rc.13", True, 40),
                      release("v1.0.0-rc.1", True, 0),
                      release("v1.0.0-rc.4", True, 0),
                      release("v0.5.3", False, 20),
                      release("v0.6.0-rc.12", True, 30),
                      {**release("v0.7.0", False, 10000), "draft": True},
                  ]))
    context.route("https://script.google.com/macros/s/**", lambda route:
                  json_response(route, {"ok": True, "registered": 7, "online": 0,
                                        "checked": 1798123087, "window_seconds": 300}))
    context.route("https://nexora-ai.nexora-shikami.workers.dev/supporters?**", lambda route:
                  json_response(route, {
                      "configured": True, "providers": ["test-fixture"],
                      "count": 1, "leaders": [
                          {"name": "DO NOT DISPLAY THIS TEST NAME", "amount": None, "anonymous": True, "founding": True},
                      ], "recent": [],
                  } if "period=month" in route.request.url else {
                      "configured": False, "providers": [], "count": 0, "leaders": [], "recent": [],
                  }))


def check_loaded(browser):
    context = browser.new_context(viewport={"width": 1440, "height": 960}, locale="ru-RU", reduced_motion="reduce")
    install_test_routes(context)
    page = context.new_page()
    errors = []
    failed_local_assets = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("response", lambda response: failed_local_assets.append(response.url) if response.status >= 400 and response.url.startswith(BASE) else None)
    try:
        page.goto(BASE, wait_until="networkidle")
        expect(page.get_by_role("heading", name="От рейса до мечты.")).to_be_visible()
        expect(page.locator(".metrics-panel .metric strong").nth(0)).to_have_text("200")
        expect(page.locator(".metrics-panel .metric strong").nth(1)).to_have_text("7")
        expect(page.locator(".metrics-panel .metric strong").nth(2)).to_have_text("0")
        expect(page.locator(".metrics-panel")).to_contain_text("Онлайн за 5 мин.")
        assert page.locator(".lg-host").count() == 0, "Reduced-motion browser should not instantiate optical effect"
        assert page.locator("html").evaluate("(node)=>getComputedStyle(node).animationName")== "none"
        assert page.locator(".hero-primary").evaluate("(node)=>getComputedStyle(node).transitionDuration")== "0s"
        assert page.locator(".brand-mark").first.get_attribute("src")=="/NEXORA/nexora-mark.svg"
        assert page.locator("html").evaluate("(node)=>getComputedStyle(node).scrollBehavior")=="auto"
        # Gallery mouse, keyboard and zoom interaction.
        page.get_by_role("navigation", name="Разделы сайта").get_by_role("link", name="Возможности").click()
        tab = page.get_by_role("tab", name="Финансы", exact=True)
        expect(tab).to_have_attribute("aria-selected", "true")
        tab.focus()
        tab.press("ArrowRight")
        expect(page.get_by_role("tab", name="Фарм", exact=True)).to_have_attribute("aria-selected", "true")
        page.get_by_role("tab", name="Фарм", exact=True).press("End")
        expect(page.get_by_role("tab", name="Цели", exact=True)).to_have_attribute("aria-selected", "true")
        page.get_by_role("button", name="Увеличить снимок: Цели").click()
        expect(page.get_by_role("dialog")).to_be_visible()
        expect(page.get_by_role("img", name="Увеличенный снимок — Цели")).to_be_visible()
        page.keyboard.press("Escape")
        expect(page.get_by_role("dialog")).not_to_be_visible()
        expect(page.get_by_role("button", name="Увеличить снимок: Цели")).to_be_focused()
        expect(page.get_by_role("heading", name="От желания к покупке.")).to_be_visible()
        expect(page.locator(".stage-evidence")).to_contain_text("не RC5")
        expect(page.locator(".evidence-caption")).to_contain_text("не RC5")
        for name,image in (("Финансы","overview"),("Фарм","farm"),("Перекуп","resale"),("Цели","goals")):
            page.get_by_role("tab",name=name,exact=True).click()
            img=page.locator("#demo-panel img")
            expect(img).to_have_attribute("src",f"/NEXORA/screens/next-{image}.webp")
            expect(img).to_be_visible()
            img.evaluate("(node)=>node.decode()")
            assert img.evaluate("(node)=>node.naturalWidth")==1280
        assert page.locator('img[src*="/screens/dashboard.webp"], img[src*="/screens/simple.webp"]').count()==0
        # Actual URLs from the release API, without visiting/downloading external files.
        panel = page.locator("#download")
        expect(panel.get_by_role("button", name="Стабильная", exact=True)).to_have_attribute("aria-pressed","false")
        expect(panel.get_by_role("button", name="Предварительная 1.0.0-rc.4")).to_have_attribute("aria-pressed","true")
        expect(page.locator('a[href*="/releases/download/v0."]')).to_have_count(0)
        expect(panel.get_by_role("link", name="РЕКОМЕНДУЕМ Установщик Nexora-Setup.exe · Windows x64")).to_have_attribute("href", REPO+"/download/v1.0.0-rc.4/Nexora-Setup.exe")
        expect(panel.get_by_role("link", name="Подпись", exact=True)).to_have_attribute("href", REPO+"/download/v1.0.0-rc.4/SHA256SUMS.sig")
        expect(panel.get_by_role("link", name="SHA-256")).to_have_attribute("href", REPO+"/download/v1.0.0-rc.4/SHA256SUMS.txt")
        # Historical stable 0.5.3 must never be offered under the empty stable tab.
        panel.get_by_role("button", name="Стабильная", exact=True).click()
        expect(panel.get_by_role("button", name="Стабильная", exact=True)).to_have_attribute("aria-pressed","true")
        expect(panel.get_by_role("status")).to_have_text("Стабильная версия ещё не выпущена.")
        expect(panel.locator('a[href*="/releases/download/"],a[href*="/releases/tag/"]')).to_have_count(0)
        panel.get_by_role("button", name="Предварительная 1.0.0-rc.4").click()
        expect(panel.get_by_role("link", name="РЕКОМЕНДУЕМ Установщик Nexora-Setup.exe · Windows x64")).to_have_attribute("href", REPO+"/download/v1.0.0-rc.4/Nexora-Setup.exe")
        # FAQ and genuine help remain; donation UI is deferred in stable.
        page.get_by_text("Чем отличаются Setup и Portable?", exact=True).click()
        expect(page.get_by_text("Setup устанавливает программу", exact=False)).to_be_visible()
        expect(page.locator("section.supporters-section")).to_have_count(0)
        expect(page.locator(".provider-buttons,.method-status-panel,.support-status")).to_have_count(0)
        expect(page.locator(".site-header a[href='#supporters'],.site-footer a[href='#supporters']")).to_have_count(0)
        expect(page.locator("#faq a[href$='/issues']")).to_have_attribute("href","https://github.com/Sh1kami/NEXORA/issues")
        expect(page.locator(".site-footer a[href$='/issues']")).to_have_attribute("href","https://github.com/Sh1kami/NEXORA/issues")
        expect(page.locator("#faq #supporters")).to_have_count(1)
        language = page.locator(".site-language")
        expect(language.get_by_role("button", name="RU — Русский")).to_have_attribute("aria-pressed","true")
        language.get_by_role("button", name="UA — Українська").click()
        expect(page.locator("html")).to_have_attribute("lang","uk")
        expect(page.get_by_role("heading",name="Від рейсу до мрії.")).to_be_visible()
        expect(page.get_by_text("Чи потрібна підписка або реєстрація?",exact=True)).to_be_visible()
        expect(page.get_by_role("link",name="Конфіденційність")).to_have_attribute("href","/NEXORA/privacy.html")
        panel.get_by_role("button",name="Стабільна",exact=True).click()
        expect(panel.get_by_role("status")).to_have_text("Стабільну версію ще не випущено.")
        expect(panel.locator('a[href*="/releases/download/"]')).to_have_count(0)
        panel.get_by_role("button",name="Попередня 1.0.0-rc.4").click()
        expect(panel.locator(".download-row.recommended")).to_have_attribute("href",REPO+"/download/v1.0.0-rc.4/Nexora-Setup.exe")
        expect(page.locator("section.supporters-section")).to_have_count(0)
        language.get_by_role("button", name="EN — English").click()
        expect(page.locator("html")).to_have_attribute("lang","en")
        expect(page.get_by_role("heading",name="From a trip to a dream.")).to_be_visible()
        expect(page.get_by_text("Do I need a subscription or an account?",exact=True)).to_be_visible()
        expect(page.get_by_role("link",name="Privacy",exact=True)).to_have_attribute("href","/NEXORA/privacy.html")
        panel.get_by_role("button",name="Stable",exact=True).click()
        expect(panel.get_by_role("status")).to_have_text("A stable version has not been released yet.")
        expect(panel.locator('a[href*="/releases/download/"]')).to_have_count(0)
        panel.get_by_role("button",name="Preview 1.0.0-rc.4").click()
        expect(page.locator("#download").get_by_role("link",name="RECOMMENDED Installer Nexora-Setup.exe · Windows x64")).to_have_attribute("href",REPO+"/download/v1.0.0-rc.4/Nexora-Setup.exe")
        expect(page.locator("section.supporters-section")).to_have_count(0)
        # Language selection is site-wide and persists across a reload.
        page.reload(wait_until="networkidle")
        expect(page.locator("html")).to_have_attribute("lang","en")
        expect(page.get_by_role("heading",name="From a trip to a dream.")).to_be_visible()
        expect(page.locator(".site-language").get_by_role("button",name="EN — English")).to_have_attribute("aria-pressed","true")
        page.locator(".site-language").get_by_role("button",name="RU — Русский").click()
        expect(page.locator("html")).to_have_attribute("lang","ru")
        # No historical release links.
        expect(page.get_by_role("link", name="История изменений")).to_have_attribute("href", "https://github.com/Sh1kami/NEXORA/blob/main/CHANGELOG.md")
        expect(page.locator('a[href*="/releases/tag/v0."]')).to_have_count(0)
        expect(page.locator(".ecosystem-copy")).to_contain_text("актуальные объявления не подключены")
        # Mobile menu / controls and no whole-document horizontal clipping.
        for width in (320, 360, 430, 768, 1440, 1920):
            page.set_viewport_size({"width": width, "height": 900})
            assert page.locator("body").evaluate("(body)=>body.scrollWidth<=innerWidth+1"), f"{width}px: page overflows"
        page.set_viewport_size({"width": 430, "height": 932})
        page.evaluate("scrollTo(0,0)")
        page.get_by_role("button", name="Открыть меню").click()
        expect(page.get_by_role("navigation", name="Разделы сайта")).to_be_visible()
        page.get_by_role("navigation", name="Разделы сайта").get_by_role("link", name="Вопросы").click()
        expect(page.get_by_role("button", name="Открыть меню")).to_have_attribute("aria-expanded", "false")
        expect(page.get_by_role("navigation", name="Разделы сайта")).not_to_be_visible()
        # Existing legal page and GitHub Pages base-relative assets.
        privacy = page.get_by_role("link", name="Конфиденциальность")
        expect(privacy).to_have_attribute("href", "/NEXORA/privacy.html")
        privacy.click()
        expect(page.get_by_role("heading", name="Privacy policy")).to_be_visible()
        expect(page.get_by_role("heading", name="Политика конфиденциальности")).to_be_visible()
        assert not errors, errors
        assert not failed_local_assets, failed_local_assets
        print("PASS: release order, counts, source URLs, signatures, gallery keyboard/zoom, mobile, FAQ, RU/UK/EN, deferred donation UI and help, legal page", flush=True)
    finally:
        context.close()


def check_legacy_support_link(browser):
    for width,height in ((1440,960),(390,844)):
        context=browser.new_context(viewport={"width":width,"height":height},locale="ru-RU",reduced_motion="reduce")
        install_test_routes(context)
        try:
            page=context.new_page()
            page.goto(BASE+"#supporters",wait_until="networkidle")
            expect(page.locator("#faq #supporters")).to_have_count(1)
            page.wait_for_function("document.querySelector('#faq').getBoundingClientRect().top<=innerHeight/2 && document.querySelector('#faq').getBoundingClientRect().bottom>0")
            expect(page.locator("section.supporters-section")).to_have_count(0)
        finally:
            context.close()
    print("PASS: legacy support deep link lands at genuine FAQ on desktop and mobile",flush=True)


def check_first_stable(browser):
    context=browser.new_context(viewport={"width":1280,"height":800},locale="ru-RU",reduced_motion="reduce")
    install_test_routes(context)
    context.route("https://api.github.com/repos/Sh1kami/NEXORA/releases?**", lambda route: json_response(route, [
        release("v0.5.3",False,10),release("v1.0.0-rc.1",True,10),release("v1.0.0",False,10)]))
    try:
        page=context.new_page()
        page.goto(BASE,wait_until="networkidle")
        panel=page.locator("#download")
        expect(panel.get_by_role("button",name="Стабильная 1.0.0")).to_have_attribute("aria-pressed","true")
        expect(panel.get_by_role("button",name="Предварительная",exact=True)).to_have_attribute("aria-pressed","false")
        expect(panel.get_by_role("link",name="РЕКОМЕНДУЕМ Установщик Nexora-Setup.exe · Windows x64")).to_have_attribute("href",REPO+"/download/v1.0.0/Nexora-Setup.exe")
        expect(page.locator('a[href*="/releases/download/v0."],a[href*="/releases/download/v1.0.0-rc.1"]')).to_have_count(0)
        panel.get_by_role("button",name="Предварительная",exact=True).click()
        expect(panel.get_by_role("status")).to_have_text("Актуальная предварительная версия пока недоступна.")
        expect(panel.locator('a[href*="/releases/download/"]')).to_have_count(0)
        panel.get_by_role("button",name="Стабильная 1.0.0").click()
        expect(panel.locator(".download-row.recommended")).to_have_attribute("href",REPO+"/download/v1.0.0/Nexora-Setup.exe")
        print("PASS: eligible real 1.0 stable stays available; empty preview does not fallback",flush=True)
    finally:
        context.close()


def check_preview_preferred(browser):
    context=browser.new_context(viewport={"width":1280,"height":800},locale="ru-RU",reduced_motion="reduce")
    install_test_routes(context)
    context.route("https://api.github.com/repos/Sh1kami/NEXORA/releases?**", lambda route: json_response(route, [
        release("v1.0.0",False,10),release("v1.1.0-rc.1",True,10),release("v0.5.3",False,10)]))
    try:
        page=context.new_page()
        page.goto(BASE,wait_until="networkidle")
        panel=page.locator("#download")
        expect(panel.get_by_role("button",name="Предварительная 1.1.0-rc.1")).to_have_attribute("aria-pressed","true")
        expect(panel.locator(".download-row.recommended")).to_have_attribute("href",REPO+"/download/v1.1.0-rc.1/Nexora-Setup.exe")
        panel.get_by_role("button",name="Стабильная 1.0.0").click()
        expect(panel.locator(".download-row.recommended")).to_have_attribute("href",REPO+"/download/v1.0.0/Nexora-Setup.exe")
        expect(page.locator('a[href*="/releases/download/v0."]')).to_have_count(0)
    finally:
        context.close()


def check_no_eligible_release(browser):
    context=browser.new_context(viewport={"width":1280,"height":800},locale="ru-RU",reduced_motion="reduce")
    install_test_routes(context)
    context.route("https://api.github.com/repos/Sh1kami/NEXORA/releases?**", lambda route: json_response(route, [
        release("v0.5.3",False,10),release("v0.6.0-rc.14",True,10)]))
    try:
        page=context.new_page()
        page.goto(BASE,wait_until="networkidle")
        panel=page.locator("#download")
        expect(panel.get_by_role("button",name="Предварительная",exact=True)).to_have_attribute("aria-pressed","true")
        expect(panel.get_by_role("status")).to_have_text("Актуальная предварительная версия пока недоступна.")
        panel.get_by_role("button",name="Стабильная",exact=True).click()
        expect(panel.get_by_role("status")).to_have_text("Стабильная версия ещё не выпущена.")
        expect(page.locator('a[href*="/releases/download/"],a[href*="/releases/latest/download/"]')).to_have_count(0)
    finally:
        context.close()


def check_unavailable(browser):
    context = browser.new_context(viewport={"width": 1280, "height": 880}, locale="ru-RU")
    for pattern in ("https://api.github.com/repos/Sh1kami/NEXORA/releases?**",
                    "https://script.google.com/macros/s/**",
                    "https://nexora-ai.nexora-shikami.workers.dev/supporters?**"):
        context.route(pattern, lambda route: json_response(route, {}, 503))
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    try:
        page.goto(BASE, wait_until="networkidle")
        expect(page.locator(".metrics-panel .metric strong")).to_have_text(["—","—","—"])
        expect(page.locator(".metrics-note")).to_contain_text("Данные временно недоступны")
        expect(page.locator("#download [role=status]")).to_contain_text("Данные временно недоступны")
        expect(page.locator('a[href*="/releases/download/"],a[href*="/releases/latest/download/"]')).to_have_count(0)
        expect(page.locator("section.supporters-section")).to_have_count(0)
        expect(page.locator("#faq a[href$='/issues']")).to_have_attribute("href","https://github.com/Sh1kami/NEXORA/issues")
        assert page.locator(".lg-host").count() == 0, "No optical WebGL surface in editorial landing"
        assert not errors,errors
        print("PASS: unavailable GitHub/cloud fallback; donation UI absent; no fake data or JS errors", flush=True)
    finally:
        context.close()


def check_layout_matrix(browser):
    """Real responsive render of local built website with synthetic service responses."""
    evidence=os.environ.get("NEXORA_SITE_EVIDENCE_DIR")
    for locale,heading in (("ru-RU","От рейса до мечты."),("uk-UA","Від рейсу до мрії."),("en-US","From a trip to a dream.")):
        for width,height in ((360,640),(430,800),(768,900),(1440,960),(1920,1080)):
            context=browser.new_context(viewport={"width":width,"height":height},locale=locale,reduced_motion="reduce")
            install_test_routes(context)
            try:
                page=context.new_page()
                failures,errors=[],[]
                page.on("pageerror",lambda error:errors.append(str(error)))
                page.on("response",lambda response:failures.append(response.url) if response.status>=400 and response.url.startswith(BASE) else None)
                page.goto(BASE,wait_until="networkidle")
                expect(page.get_by_role("heading",name=heading)).to_be_visible()
                expect(page.locator(".hero-primary")).to_have_attribute("href","#download")
                assert page.evaluate("document.documentElement.scrollWidth<=innerWidth+1"), (locale,width,"overflow")
                assert page.locator(".hero-primary").evaluate("(node)=>node.getBoundingClientRect().bottom")<=height, (locale,width,"primary action below fold")
                art=page.locator(".hero-scene img")
                art.evaluate("(node)=>node.decode()")
                assert art.evaluate("(node)=>node.naturalWidth")==1280
                page.locator("#demo").scroll_into_view_if_needed()
                img=page.locator("#demo-panel img")
                img.evaluate("(node)=>node.decode()")
                assert img.evaluate("(node)=>node.naturalWidth")==1280
                page.evaluate("scrollTo(0,0)")
                assert not errors,errors
                assert not failures,failures
                if evidence:
                    target=Path(evidence)
                    target.mkdir(parents=True,exist_ok=True)
                    page.screenshot(path=target/f"{locale}-{width}x{height}-hero.png",animations="disabled")
                    page.screenshot(path=target/f"{locale}-{width}x{height}-full.png",full_page=True,animations="disabled")
                print("PASS layout",locale,width,height,flush=True)
            finally:
                context.close()


def main():
    server = subprocess.Popen(["npm","run","preview","--","--host","127.0.0.1","--port","4188","--strictPort"],
                              cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
    try:
        for _ in range(60):
            try:
                if urllib.request.urlopen(BASE, timeout=1).status==200:
                    break
            except OSError:
                pass
            time.sleep(.25)
        else:
            raise RuntimeError("Built Vite preview did not start")
        with sync_playwright() as pw:
            binary = os.environ.get("NEXORA_CHROMIUM_EXECUTABLE")
            kwargs = {"executable_path": binary, "args": ["--no-sandbox","--disable-gpu","--disable-dev-shm-usage"]} if binary else {}
            browser = pw.chromium.launch(**kwargs)
            try:
                check_loaded(browser)
                check_legacy_support_link(browser)
                check_unavailable(browser)
                check_first_stable(browser)
                check_preview_preferred(browser)
                check_no_eligible_release(browser)
                check_layout_matrix(browser)
            finally:
                browser.close()
    finally:
        server.terminate()
        try:
            server.wait(timeout=8)
        except subprocess.TimeoutExpired:
            server.kill()


if __name__=="__main__":
    main()
