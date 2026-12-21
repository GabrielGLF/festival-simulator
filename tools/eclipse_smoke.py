"""Valida a inicialização no Chrome sem GPU dedicada e captura o palco."""
import base64
from playwright.sync_api import sync_playwright

with sync_playwright() as p:
    browser = p.chromium.launch(channel="chrome", args=[
        "--enable-unsafe-swiftshader", "--use-angle=swiftshader",
        "--disable-dev-shm-usage"])
    page = browser.new_page(viewport={"width": 896, "height": 438})
    page.on("pageerror", lambda error: print(str(error)[:500]))
    page.add_init_script("localStorage.setItem('festivalHudHidden','1')")
    page.goto("http://127.0.0.1:8765/?look=eclipse&backend=webgl2")
    page.wait_for_selector("#loading", state="detached", timeout=150000)
    page.set_default_timeout(150000)
    page.wait_for_function('document.querySelector("#hud-extra").textContent.includes("hero referencia")')
    print(page.locator("#hud-extra").text_content(), flush=True)
    page.wait_for_timeout(6000)
    data = page.screenshot(path="eclipse.jpg",type="jpeg",quality=88,timeout=180000)
    encoded = base64.b64encode(data).decode()
    for i in range(0,len(encoded),2048):
        print("PREVIEW_JPG="+encoded[i:i+2048])
    assert page.locator("#look-switch").text_content() == "Voltar ao show original"
    browser.close()
