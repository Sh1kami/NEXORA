"""Real synthetic-desktop composition proof, never a user desktop screenshot.

Called only by the guarded stable user-flow QA on disposable hosted Windows.
Uses its actual candidate, real WebView2 and local-only fresh fixture. A paired
black/white background tests passed-through light; inverse horizontal stripes
test native blur detail reduction. No screenshots of other apps are needed.
"""
from __future__ import annotations
import json
import math
import os
from pathlib import Path
import subprocess
import time

ROOT=Path(__file__).resolve().parent.parent
HOST_VISUAL_CHECKS={"desktopComposition","nativeBlurVerifiedOrUnsupported"}
METRIC_KEYS={"desktop","nativeBlur","outsideContrast","opaqueEdgeContrast",
            "clearEdgeContrast","clearEdgeUniformity","clearFineContrast",
            "blurredEdgeContrast","blurredFineContrast","opaqueWorkspaceContrast",
            "clearWorkspaceContrast","blurredWorkspaceContrast"}


def composition_proof_valid(report):
    """Fail closed: an unsupported-policy blur is not a verified blur."""
    if not isinstance(report,dict) or set(report)!=METRIC_KEYS:
        return False
    if report["desktop"]!="verified" or report["nativeBlur"] not in ("verified","policy-disabled"):
        return False
    def number(key):
        value=report[key]
        return type(value) in (int,float) and math.isfinite(value) and 0<=value<=255
    fixed=("outsideContrast","opaqueEdgeContrast","clearEdgeContrast",
           "clearEdgeUniformity","clearFineContrast","blurredEdgeContrast",
           "opaqueWorkspaceContrast","clearWorkspaceContrast","blurredWorkspaceContrast")
    if not all(number(key) for key in fixed):
        return False
    if not (report["outsideContrast"]>=170 and report["opaqueEdgeContrast"]<=6
            and report["clearEdgeContrast"]>=20 and report["clearEdgeUniformity"]<=18
            and report["clearFineContrast"]>=12 and report["blurredEdgeContrast"]>=12
            and report["opaqueWorkspaceContrast"]<=6 and report["clearWorkspaceContrast"]>=15
            and report["blurredWorkspaceContrast"]>=10):
        return False
    if report["nativeBlur"]=="policy-disabled":
        # Policy-disabled fallback must still pass desktop light through.
        return report["blurredFineContrast"] is None
    return (number("blurredFineContrast")
            and report["blurredFineContrast"]<=report["clearFineContrast"]*.7)


def verify_main_surface(smoke, hwnd, port, node_env, output, work):
    if (os.name!="nt" or os.environ.get("GITHUB_ACTIONS")!="true"
            or os.environ.get("RUNNER_ENVIRONMENT")!="github-hosted" or not __debug__):
        raise RuntimeError("Composition capture requires disposable hosted Windows QA")
    import tkinter as tk
    from PIL import ImageChops, ImageGrab, ImageStat
    from vexora_native_smoke import redact_diagnostics
    c,w=smoke.c,smoke.w
    output.mkdir(parents=True,exist_ok=False)
    previous=smoke.set_thread_dpi(c.c_void_p(-4))
    metrics={"desktop":"unverified","nativeBlur":"unverified",
             "outsideContrast":None,"opaqueEdgeContrast":None,"clearEdgeContrast":None,
             "clearEdgeUniformity":None,"clearFineContrast":None,
             "blurredEdgeContrast":None,"blurredFineContrast":None,
             "opaqueWorkspaceContrast":None,"clearWorkspaceContrast":None,"blurredWorkspaceContrast":None}
    backdrop=None
    original=None
    attempted=False
    try:
        screen=smoke.bind(smoke.user,"GetSystemMetrics",c.c_int,c.c_int)
        width,height=screen(0),screen(1)
        app_w,app_h=min(1280,width-64),min(800,height-64)
        assert app_w>=800 and app_h>=540,"Display too small for representative composition QA"
        original=w.RECT()
        smoke.check(smoke.get_rect(hwnd,c.byref(original)))
        backdrop=tk.Tk()
        backdrop.overrideredirect(True)
        backdrop.geometry(f"{width}x{height}+0+0")
        canvas=tk.Canvas(backdrop,highlightthickness=0,borderwidth=0)
        canvas.pack(fill="both",expand=True)
        backdrop.update()
        pattern_hwnd=smoke.get_ancestor(backdrop.winfo_id(),2)
        smoke.check(pattern_hwnd)
        topmost=c.c_void_p(-1)
        smoke.check(smoke.set_position(pattern_hwnd,topmost,0,0,0,0,0x0013))
        smoke.check(smoke.set_position(hwnd,topmost,(width-app_w)//2,(height-app_h)//2,app_w,app_h,0x0010))
        smoke.check(smoke.set_position(pattern_hwnd,hwnd,0,0,0,0,0x0013))
        bounds=w.RECT()
        smoke.check(smoke.get_rect(hwnd,c.byref(bounds)))
        actual_w,actual_h=bounds.right-bounds.left,bounds.bottom-bounds.top
        pad=16
        bbox=(bounds.left-pad,bounds.top-pad,bounds.right+pad,bounds.bottom+pad)
        assert bbox[0]>=0 and bbox[1]>=0 and bbox[2]<=width and bbox[3]<=height
        center=smoke.window_at(w.POINT(bounds.left+actual_w//2,bounds.top+actual_h//2))
        assert smoke.get_ancestor(center,2)==hwnd,"Candidate not on top of its synthetic backing window"
        for x,y in ((bounds.left-pad//2,bounds.top+actual_h//2),
                    (bounds.right+pad//2,bounds.top+actual_h//2),
                    (bounds.left+actual_w//2,bounds.bottom+pad//2)):
            assert smoke.get_ancestor(smoke.window_at(w.POINT(x,y)),2)==pattern_hwnd,"Synthetic backing not visible"
        dpi=smoke.bind(smoke.user,"GetDpiForWindow",w.UINT,w.HWND)(hwnd) or 96
        scale=dpi/96
        y0=pad+max(round(48*scale),actual_h//5)
        y1=pad+actual_h-max(round(48*scale),actual_h//5)
        p3=max(2,round(3*scale));p7=max(p3+1,round(7*scale))
        # Narrow gaps inside the WebView and outside panels. Near/deeper
        # paired responses must agree: the old extra outer band fails.
        near=((pad+p3,y0,pad+p3+1,y1),(pad+actual_w-p3-1,y0,pad+actual_w-p3,y1))
        deeper=((pad+p7,y0,pad+p7+1,y1),(pad+actual_w-p7-1,y0,pad+actual_w-p7,y1))
        outside=((2,y0,pad-2,y1),(pad+actual_w+2,y0,pad+actual_w+pad-2,y1))
        # Test the actual content region too, not only transparent resize
        # edges. A dark opaque WebView with a clear perimeter must fail.
        inset=max(32,round(42*scale))
        workspace=((pad+inset,pad+inset,pad+actual_w-inset,pad+actual_h-inset),)
        stripe=max(6,round(10*scale))
        dwm_flush=smoke.bind(c.WinDLL("dwmapi"),"DwmFlush",c.c_long)
        def settle(seconds=.7):
            end=time.monotonic()+seconds
            while time.monotonic()<end:
                backdrop.update();time.sleep(.025)
            dwm_flush()
        def paint(pattern,invert):
            canvas.delete("all")
            if pattern=="uniform":
                canvas.create_rectangle(0,0,width,height,fill="#ededed" if invert else "#101010",outline="")
            else:
                for i,y in enumerate(range(0,height,stripe)):
                    color="#ededed" if bool(i%2)==invert else "#101010"
                    canvas.create_rectangle(0,y,width,min(y+stripe,height),fill=color,outline="")
            settle()
        def capture(profile,pattern):
            frames=[]
            for invert in (False,True):
                paint(pattern,invert)
                image=ImageGrab.grab(bbox=bbox,include_layered_windows=True,all_screens=True).convert("RGB")
                assert image.size==(actual_w+2*pad,actual_h+2*pad)
                frames.append(image)
            for i,image in enumerate(frames):
                image.save(output/f"{profile}-{pattern}-{i}.png")
            return ImageChops.difference(frames[0].convert("L"),frames[1].convert("L"))
        def contrasts(diff,regions):
            return [ImageStat.Stat(diff.crop(region)).mean[0] for region in regions]
        def mean(values):
            return sum(values)/len(values)
        def probe(profile):
            child=subprocess.Popen(["node",str(ROOT/"packaging/stable_native_visual_probe.mjs"),str(port),profile],
                stdout=subprocess.PIPE,stderr=subprocess.PIPE,encoding="utf-8",errors="replace",
                env=node_env,creationflags=subprocess.CREATE_NO_WINDOW)
            deadline=time.monotonic()+45
            try:
                while child.poll() is None:
                    if time.monotonic()>deadline:
                        child.kill();child.communicate()
                        raise RuntimeError("Visual preference probe timed out")
                    backdrop.update();time.sleep(.025)
                stdout,stderr=child.communicate()
                if child.returncode:
                    raise RuntimeError(redact_diagnostics(stderr.encode("utf-8"),work))
                reply=json.loads(stdout.strip())
                assert set(reply)=={"profile","nativeBlur"} and reply["profile"]==profile
                assert reply["nativeBlur"] in (("active","policy-disabled") if profile=="blurred" else ("not-requested",))
                settle(1)
                return reply["nativeBlur"]
            finally:
                if child.poll() is None:
                    child.kill();child.communicate()
        attempted=True
        probe("opaque")
        smoke.assert_main_rounded(hwnd)
        opaque=capture("opaque","uniform")
        metrics["outsideContrast"]=round(min(contrasts(opaque,outside)),3)
        metrics["opaqueEdgeContrast"]=round(max(contrasts(opaque,near+deeper)),3)
        metrics["opaqueWorkspaceContrast"]=round(mean(contrasts(opaque,workspace)),3)
        probe("clear")
        clear=capture("clear","uniform")
        near_values,deeper_values=contrasts(clear,near),contrasts(clear,deeper)
        metrics["clearEdgeContrast"]=round(min(near_values+deeper_values),3)
        metrics["clearWorkspaceContrast"]=round(mean(contrasts(clear,workspace)),3)
        metrics["clearEdgeUniformity"]=round(max(abs(a-b) for a,b in zip(near_values,deeper_values)),3)
        fine=capture("clear","fine")
        metrics["clearFineContrast"]=round(mean(contrasts(fine,near+deeper)),3)
        metrics["desktop"]="verified"
        support=probe("blurred")
        blurred=capture("blurred","uniform")
        blurred_fine=capture("blurred","fine")
        metrics["blurredEdgeContrast"]=round(min(contrasts(blurred,near+deeper)),3)
        metrics["blurredWorkspaceContrast"]=round(mean(contrasts(blurred,workspace)),3)
        if support=="active":
            metrics["nativeBlur"]="verified"
            metrics["blurredFineContrast"]=round(mean(contrasts(blurred_fine,near+deeper)),3)
        else:
            metrics["nativeBlur"]="policy-disabled"
        assert composition_proof_valid(metrics),f"Native desktop composition regression: {metrics}"
        return metrics
    finally:
        try:
            if attempted:
                probe("restore")
        finally:
            try:
                if original is not None:
                    smoke.check(smoke.set_position(hwnd,c.c_void_p(-2),original.left,original.top,
                                original.right-original.left,original.bottom-original.top,0x0010))
                    time.sleep(.5)
            finally:
                if backdrop is not None:backdrop.destroy()
                if previous:smoke.set_thread_dpi(previous)
                (output/"metrics.json").write_text(json.dumps(metrics,indent=2),encoding="utf-8")
