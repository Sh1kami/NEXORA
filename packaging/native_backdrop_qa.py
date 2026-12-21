"""Inspect real Windows composition against an artificial background on a hosted runner."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import shutil
import sqlite3
import tempfile
import time
import tkinter as tk

from PIL import ImageChops, ImageGrab, ImageStat

from live_update_windows import RunnerDesktop
from smoke_windows import c, get_ancestor, get_rect, post_message, run_app, seed_upgrade_state, set_position, set_thread_dpi, w, check


def main():
    if os.environ.get('GITHUB_ACTIONS') != 'true':
        raise RuntimeError('This capture is restricted to a disposable hosted runner desktop.')
    parser=argparse.ArgumentParser()
    parser.add_argument('candidate',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    output=args.output.resolve()
    output.mkdir(parents=True,exist_ok=True)
    set_thread_dpi(c.c_void_p(-4))
    background=tk.Tk()
    background.overrideredirect(True)
    width,height=background.winfo_screenwidth(),background.winfo_screenheight()
    background.geometry(f'{width}x{height}+0+0')
    canvas=tk.Canvas(background,highlightthickness=0)
    canvas.pack(fill='both',expand=True)

    def paint(invert):
        canvas.delete('all')
        for y0,y1,size in ((0,height//2,16),(height//2,height,64)):
            for index,x in enumerate(range(0,width,size)):
                color='#f0f0f0' if bool(index%2)==invert else '#101010'
                canvas.create_rectangle(x,y0,min(x+size,width),y1,fill=color,outline='')
        end=time.monotonic()+0.75
        while time.monotonic()<end:
            background.update()
            time.sleep(.025)

    def contrast(first,second):
        return round(ImageStat.Stat(ImageChops.difference(first.convert('L'),second.convert('L'))).mean[0],3)

    report={'screen':[width,height],'profiles':[]}
    try:
        if width<880 or height<680:
            raise RuntimeError('Hosted display is too small for a representative app window.')
        paint(False)
        baseline=ImageGrab.grab(bbox=(40,40,width-40,height-40))
        paint(True)
        opposite=ImageGrab.grab(bbox=(40,40,width-40,height-40))
        report['backgroundContrast']=contrast(baseline,opposite)
        baseline.save(output/'background-original.png')
        if report['backgroundContrast']<50:
            raise RuntimeError('Hosted display capture does not expose the artificial background.')
        with RunnerDesktop() as desktop,tempfile.TemporaryDirectory(prefix='nexora-native-blur-',ignore_cleanup_errors=True) as directory:
            work=Path(directory)
            exe=work/'Nexora.exe'
            shutil.copy2(args.candidate/'Nexora.exe',exe)
            environment={'LOCALAPPDATA':str(work/'appdata'),'HTTPS_PROXY':'http://127.0.0.1:1','ALL_PROXY':'http://127.0.0.1:1'}
            run_app(desktop,exe,environment=environment,measure=False)
            database=work/'nexora-data'/'ledger.sqlite3'
            seed_upgrade_state(database)
            for strength in (0,1,5,20,50,100):
                with closing(sqlite3.connect(database)) as db,db:
                    db.executemany('INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)',[
                        ('ui_locale','ru'),('active_server','QA upgrade'),('cloud_disabled','1'),('cloud_prompt_dismissed','1'),
                        ('ui_advanced','0'),('updates_start','0'),('updates_background','0'),('close_to_tray','0'),
                        ('ui_window_opacity','35'),('ui_theme','oled'),('ui_background','solid'),('ui_experimental_glass','1'),
                        ('ui_glass_system_blur','1'),('ui_backdrop_strength',str(strength)),('ui_effects','high'),('ui_reduced_motion','1')])
                with desktop.start(exe,environment=environment) as app:
                    deadline=time.monotonic()+20
                    while time.monotonic()<deadline:
                        hwnd=app.windows().get('NEXORA')
                        if hwnd:break
                        time.sleep(.1)
                    else:raise RuntimeError('NEXORA native window not found.')
                    app_width=min(width-48,1280)
                    app_height=min(height-48,800)
                    # The background must sit immediately below the client. Other runner windows
                    # may have appeared above it during startup.
                    pattern_window=get_ancestor(background.winfo_id(),2)
                    check(pattern_window)
                    topmost=c.c_void_p(-1)
                    check(set_position(pattern_window,topmost,0,0,0,0,0x0013))
                    check(set_position(hwnd,topmost,(width-app_width)//2,(height-app_height)//2,app_width,app_height,0x0010))
                    check(set_position(pattern_window,hwnd,0,0,0,0,0x0013))
                    bounds=w.RECT()
                    check(get_rect(hwnd,c.byref(bounds)))
                    crop=(bounds.left+30,bounds.top+70,bounds.right-30,bounds.bottom-30)
                    time.sleep(2)
                    paint(False)
                    first=ImageGrab.grab(bbox=crop)
                    paint(True)
                    second=ImageGrab.grab(bbox=crop)
                    first.save(output/f'blur-{strength:03d}.png')
                    second.save(output/f'blur-{strength:03d}-inverted.png')
                    split=height//2-crop[1]
                    top=(0,0,first.width,max(1,min(first.height,split)))
                    bottom=(0,top[3],first.width,first.height)
                    values={'strength':strength,'overallContrast':contrast(first,second),
                            'fineContrast':contrast(first.crop(top),second.crop(top)),
                            'coarseContrast':contrast(first.crop(bottom),second.crop(bottom))}
                    report['profiles'].append(values)
                    print(json.dumps(values),flush=True)
                    (output/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
                    check(post_message(hwnd,0x0010,0,0))
                    app.wait(10000)
        values={profile['strength']:profile for profile in report['profiles']}
        clear=values[0]['fineContrast']
        report['transparent']=clear>3
        report['gentleFirstStep']=values[1]['fineContrast']>=clear*.85
        report['blurReducesFineDetail']=values[100]['fineContrast']<clear*.65
        report['gradualBlur']=(values[5]['fineContrast']>values[50]['fineContrast']+.5 and
                               values[50]['coarseContrast']>values[100]['coarseContrast']+.5)
        assert all(report[key] for key in ('transparent','gentleFirstStep','blurReducesFineDetail','gradualBlur')),report
    finally:
        (output/'result.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
        background.destroy()


if __name__=='__main__':
    main()
