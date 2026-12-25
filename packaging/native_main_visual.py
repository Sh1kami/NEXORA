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
import sys
import time

ROOT=Path(__file__).resolve().parent.parent
HOST_VISUAL_CHECKS={"desktopComposition","nativeBlurVerifiedOrUnsupported"}
FALLBACK_REASONS={"server-policy","remote-session","compositor-disabled",
                  "policy-disabled","effects-unsupported","effects-slow"}
METRIC_KEYS={"desktop","nativeBlur","hostEvidence","outsideContrast","opaqueEdgeContrast",
            "clearEdgeContrast","clearEdgeUniformity","clearFineContrast",
            "blurredEdgeContrast","blurredFineContrast","opaqueWorkspaceContrast",
            "clearWorkspaceContrast","blurredWorkspaceContrast","nonClientRenderingDisabled",
            "perimeterClearColorDelta","perimeterBlurredColorDelta"}


def composition_proof_valid(report):
    """Require real workspace light, and real detail attenuation or clear fallback."""
    if not isinstance(report,dict) or set(report)!=METRIC_KEYS:
        return False
    reason=report["nativeBlur"]
    if report["desktop"]!="verified" or not isinstance(reason,str) or reason not in FALLBACK_REASONS|{"verified"}:
        return False
    host=report["hostEvidence"]
    if not isinstance(host,dict) or set(host)!={"productType","remoteSession","wtsProtocol","compositionEnabled"}:
        return False
    if (type(host["productType"]) is not int or host["productType"] not in (1,2,3)
            or type(host["remoteSession"]) is not bool
            or (host["wtsProtocol"] is not None and (type(host["wtsProtocol"]) is not int or host["wtsProtocol"] not in (0,1,2)))
            or (host["compositionEnabled"] is not None and type(host["compositionEnabled"]) is not bool)):
        return False
    server=host["productType"] in (2,3)
    remote=host["remoteSession"] or host["wtsProtocol"] in (1,2)
    # Verify independently observed Windows product/session/composition
    # evidence; policy/effects reasons come from exact successful native
    # capability queries, not from a failed pixel test or generic error.
    if server != (reason=="server-policy"):
        return False
    if not server and remote != (reason=="remote-session"):
        return False
    if not server and not remote and host["compositionEnabled"] is False and reason!="compositor-disabled":
        return False
    if reason=="compositor-disabled" and host["compositionEnabled"] is not False:
        return False
    def number(key):
        value=report[key]
        return type(value) in (int,float) and math.isfinite(value) and 0<=value<=255
    if not all(number(key) for key in METRIC_KEYS-{"desktop","nativeBlur","hostEvidence","nonClientRenderingDisabled"}):
        return False
    # A colored strip can have the same background light response as its
    # neighbor. Require absolute RGB uniformity, not just contrast, along
    # all four straight sides (the rounded corners are tested separately).
    if (report["nonClientRenderingDisabled"] is not True
            or report["perimeterClearColorDelta"]>6 or report["perimeterBlurredColorDelta"]>6):
        return False
    if not (report["outsideContrast"]>=170 and report["opaqueEdgeContrast"]<=6
            and report["clearEdgeContrast"]>=20 and report["clearEdgeUniformity"]<=18
            and report["clearFineContrast"]>=12 and report["blurredEdgeContrast"]>=12
            and report["opaqueWorkspaceContrast"]<=6 and report["clearWorkspaceContrast"]>=15
            and report["blurredWorkspaceContrast"]>=10):
        return False
    if reason in FALLBACK_REASONS:
        # Explicit fallback must be an actual removed host layer. Require
        # clear broad, fine AND workspace responses to remain near baseline.
        return all(abs(report[actual]-report[baseline])<=max(5,report[baseline]*.15)
                   for actual,baseline in (("blurredEdgeContrast","clearEdgeContrast"),
                    ("blurredFineContrast","clearFineContrast"),("blurredWorkspaceContrast","clearWorkspaceContrast")))
    # A black sheet with partial opacity attenuates broad and fine light
    # equally. Compare normalized fine/broad response to reject fake blur.
    return (report["blurredFineContrast"]*report["clearEdgeContrast"]
            <=.7*report["clearFineContrast"]*report["blurredEdgeContrast"])


def titlebar_ghost_delta(frames,pad,width,height,scale):
    """Detect local glyph/edge contrast in the otherwise hidden native title.

    The existing perimeter average samples the central straight edges; a
    small ghost '?' or close glyph in either top corner could evade it.
    Compare nearby pixels inside the unobstructed titlebar, keeping away
    from the rounded arc. A uniform/slowly varying glass tint has no sharp
    local contrast; a ghost glyph does. The caller uses the same <=6 bound.
    """
    from PIL import ImageChops
    offset=max(2,round(3*scale))
    inset=max(offset+1,round(8*scale))
    extent=min(width//3,round(220*scale))
    top=round(14*scale)
    bottom=min(height//6,round(38*scale))
    assert extent>inset+offset and bottom>top+offset
    zones=((pad+inset,pad+top,pad+extent,pad+bottom),
           (pad+width-extent,pad+top,pad+width-inset,pad+bottom))
    peaks=[]
    for frame in frames:
        for x0,y0,x1,y1 in zones:
            for dx,dy in ((offset,0),(0,offset)):
                a=frame.crop((x0,y0,x1-dx,y1-dy))
                b=frame.crop((x0+dx,y0+dy,x1,y1))
                peaks.extend(high for _,high in ImageChops.difference(a,b).getextrema())
    return max(peaks)


def host_evidence(smoke):
    c,w=smoke.c,smoke.w
    product=int(sys.getwindowsversion().product_type)
    metric=smoke.bind(smoke.user,"GetSystemMetrics",c.c_int,c.c_int)
    remote=bool(metric(0x1000)) # SM_REMOTESESSION
    protocol=None
    wts=c.WinDLL("wtsapi32")
    query=smoke.bind(wts,"WTSQuerySessionInformationW",w.BOOL,w.HANDLE,w.DWORD,c.c_int,
                     c.POINTER(c.c_void_p),c.POINTER(w.DWORD))
    free=smoke.bind(wts,"WTSFreeMemory",None,c.c_void_p)
    buffer=c.c_void_p()
    length=w.DWORD()
    try:
        if query(None,0xffffffff,16,c.byref(buffer),c.byref(length)) and buffer.value and length.value>=2:
            protocol=int(c.cast(buffer,c.POINTER(c.c_ushort)).contents.value)
    finally:
        if buffer.value:free(buffer)
    dwm=smoke.bind(c.WinDLL("dwmapi"),"DwmIsCompositionEnabled",c.c_long,c.POINTER(w.BOOL))
    enabled=w.BOOL()
    composition=bool(enabled.value) if dwm(c.byref(enabled))>=0 else None
    return {"productType":product,"remoteSession":remote,"wtsProtocol":protocol,"compositionEnabled":composition}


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
    metrics={"desktop":"unverified","nativeBlur":"unverified","hostEvidence":host_evidence(smoke),
             "outsideContrast":None,"opaqueEdgeContrast":None,"clearEdgeContrast":None,
             "clearEdgeUniformity":None,"clearFineContrast":None,
             "blurredEdgeContrast":None,"blurredFineContrast":None,
             "opaqueWorkspaceContrast":None,"clearWorkspaceContrast":None,"blurredWorkspaceContrast":None,
             "nonClientRenderingDisabled":None,"perimeterClearColorDelta":None,"perimeterBlurredColorDelta":None}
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
        def capture(profile,pattern,raw=False):
            frames=[]
            for invert in (False,True):
                paint(pattern,invert)
                image=ImageGrab.grab(bbox=bbox,include_layered_windows=True,all_screens=True).convert("RGB")
                assert image.size==(actual_w+2*pad,actual_h+2*pad)
                frames.append(image)
            for i,image in enumerate(frames):
                image.save(output/f"{profile}-{pattern}-{i}.png")
            return frames if raw else ImageChops.difference(frames[0].convert("L"),frames[1].convert("L"))
        def perimeter_delta(frames):
            # A real physical-DPI 1–8 DIP resize strip compared to a deeper
            # 14 DIP sample at the same position. Sample left/right/top/bottom
            # away from corners, with only inner content hidden by the probe.
            # Measure channel differences in BOTH synthetic desktop colors.
            x0=pad+actual_w//5;x1=pad+actual_w-actual_w//5
            def strips(depth):
                d=max(1,round(depth*scale))
                return ((pad+d,y0,pad+d+1,y1),
                        (pad+actual_w-d-1,y0,pad+actual_w-d,y1),
                        (x0,pad+d,x1,pad+d+1),
                        (x0,pad+actual_h-d-1,x1,pad+actual_h-d))
            references=strips(14)
            straight=max(max(ImageStat.Stat(ImageChops.difference(image.crop(near),image.crop(ref))).mean)
                         for image in frames for depth in (1,2,4,6,8)
                         for near,ref in zip(strips(depth),references))
            ghost=titlebar_ghost_delta(frames,pad,actual_w,actual_h,scale)
            return round(max(straight,ghost),3)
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
                assert reply["nativeBlur"] in ((FALLBACK_REASONS|{"active"}) if profile in {"blurred","perimeter-blurred"} else {"not-requested"})
                settle(1)
                return reply["nativeBlur"]
            finally:
                if child.poll() is None:
                    child.kill();child.communicate()
        # Check that the localized metric actually rejects a tiny synthetic
        # ghost before measuring the real app. These generated images are
        # not part of the production pixel result.
        from PIL import Image, ImageDraw
        clean=Image.new("RGB",(actual_w+2*pad,actual_h+2*pad),(32,32,32))
        assert titlebar_ghost_delta([clean],pad,actual_w,actual_h,scale)==0
        marked=clean.copy()
        center_x=pad+actual_w-round(40*scale)
        center_y=pad+round(24*scale)
        d=max(1,round(scale))
        ImageDraw.Draw(marked).rectangle((center_x,center_y,center_x+d,center_y+d),fill=(80,80,80))
        assert titlebar_ghost_delta([marked],pad,actual_w,actual_h,scale)>6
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
        metrics["nativeBlur"]="verified" if support=="active" else support
        metrics["blurredFineContrast"]=round(mean(contrasts(blurred_fine,near+deeper)),3)
        # Absolute color proof at the requested fresh default (85% tint and
        # gentle real native blur preference). Full workspace proof above
        # remains separate and cannot be satisfied by a hidden UI.
        probe("perimeter-clear")
        metrics["perimeterClearColorDelta"]=perimeter_delta(capture("perimeter-clear","uniform",raw=True))
        assert probe("perimeter-blurred")==support,"Native blur capability changed during the same isolated run"
        metrics["perimeterBlurredColorDelta"]=perimeter_delta(capture("perimeter-blurred","uniform",raw=True))
        dwm_get=smoke.bind(c.WinDLL("dwmapi"),"DwmGetWindowAttribute",c.c_long,w.HWND,w.DWORD,c.c_void_p,w.DWORD)
        enabled=w.BOOL()
        # DWMWA_NCRENDERING_ENABLED=1; read the actual candidate window state.
        hr=dwm_get(hwnd,1,c.byref(enabled),c.sizeof(enabled))
        metrics["nonClientRenderingDisabled"]=hr>=0 and not bool(enabled.value)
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
