import test from 'node:test';
import assert from 'node:assert/strict';
import {createServiceMonitor,SERVICE_INTERVAL_MS,SERVICE_STALE_MS} from '../src/service-monitor.ts';
import {windowOpacity,systemBackdropEnabled,backdropStrength,startupBackdropStrength,preferredBackdropStrength,DEFAULT_MAIN_WINDOW_OPACITY,DEFAULT_MAIN_BACKDROP_STRENGTH} from '../src/appearance.ts';
const flush=async()=>{for(let i=0;i<8;i++)await Promise.resolve();};

test('default glass is translucent but explicit opacity/blur and auxiliary choices remain authoritative',()=>{
  assert.equal(DEFAULT_MAIN_WINDOW_OPACITY,85);
  assert.equal(DEFAULT_MAIN_BACKDROP_STRENGTH,15);
  assert.equal(windowOpacity({},true),85);
  assert.equal(windowOpacity({ui_window_opacity:'60'},true),60);
  assert.equal(startupBackdropStrength({}),15);
  assert.equal(startupBackdropStrength({ui_glass_system_blur:'0'}),0);
  assert.equal(startupBackdropStrength({ui_window_opacity:'100'}),0);
  assert.equal(startupBackdropStrength({ui_glass_system_blur:'1',ui_backdrop_strength:'63'}),63);
  assert.equal(systemBackdropEnabled({},true),true);
  assert.equal(backdropStrength({},true),15);
  assert.equal(systemBackdropEnabled({ui_glass_system_blur:''},true),true);
  assert.equal(systemBackdropEnabled({ui_glass_system_blur:'0'},true),false);
  assert.equal(preferredBackdropStrength({ui_glass_system_blur:'0'},true),15);
  assert.equal(systemBackdropEnabled({ui_glass_system_blur:'1'},true),true);
  assert.equal(backdropStrength({ui_glass_system_blur:'1'},true),15);
  assert.equal(windowOpacity({ui_window_opacity:'100'},true),100);
  assert.equal(windowOpacity({ui_window_opacity:'74'},true),74);
  assert.equal(backdropStrength({ui_window_opacity:'100',ui_glass_system_blur:'1'},true),0);
  assert.equal(windowOpacity({ui_window_opacity:'0'},true),0);
  assert.equal(backdropStrength({ui_window_opacity:'65',ui_glass_system_blur:'0'},true),0);
  assert.equal(backdropStrength({ui_window_opacity:'65',ui_glass_system_blur:'1',ui_backdrop_strength:'88'},true),88);
  assert.equal(windowOpacity({},false),100);
  assert.equal(backdropStrength({},false),0);
  assert.equal(backdropStrength({ui_glass_system_blur:'1'},false),45);
  assert.equal(windowOpacity({ui_window_opacity:'70'},true),70);
  assert.equal(backdropStrength({ui_window_opacity:'70',ui_glass_system_blur:'0',ui_backdrop_strength:'45'},true),0);
  assert.equal(preferredBackdropStrength({ui_window_opacity:'70',ui_glass_system_blur:'0',ui_backdrop_strength:'45'},true),45);
});

test('startup and active server change, stale/offline, throttle, dedup, truthful failures and cleanup',async()=>{
  let now=0,visible=true,online=true,calls=0,status,queue=[];
  const monitor=createServiceMonitor({
    read:()=>{calls++;return new Promise((resolve,reject)=>queue.push({resolve,reject}));},
    onStatus:value=>status=value,now:()=>now,visible:()=>visible,online:()=>online,
  });
  monitor.setServer('Phoenix');await flush();
  assert.equal(calls,1);assert.equal(status.checking,true);assert.equal(status.state,'unknown');
  const same=monitor.check(true);await flush();assert.equal(calls,1);
  monitor.setServer('Dallas');assert.equal(status.state,'unknown');
  queue.shift().resolve({storage:true,ai:true});await same;await flush();
  assert.equal(status.state,'unknown');assert.equal(calls,2);
  queue.shift().resolve({storage:false,ai:true});await flush();assert.equal(status.state,'error');
  await monitor.check();assert.equal(calls,2);
  now+=SERVICE_INTERVAL_MS;const periodic=monitor.check();await flush();assert.equal(calls,3);
  queue.shift().resolve({storage:true,ai:true});await periodic;assert.equal(status.state,'ready');
  now+=SERVICE_STALE_MS;visible=false;await monitor.check();assert.equal(status.state,'stale');assert.equal(calls,3);
  visible=true;const fresh=monitor.check();await flush();assert.equal(calls,4);
  queue.shift().reject(new Error('IPC unavailable'));await fresh;assert.equal(status.state,'unknown');
  const manual=monitor.check(true);await flush();queue.shift().resolve({storage:true,ai:true});await manual;assert.equal(status.state,'ready');
  online=false;monitor.connectionChanged();assert.equal(status.state,'stale');await monitor.check(true);assert.equal(calls,5);
  online=true;monitor.connectionChanged();await flush();assert.equal(calls,6);assert.equal(status.state,'stale');
  queue.shift().resolve({storage: 'yes',ai:true});await flush();assert.equal(status.state,'unknown');
  const stopped=monitor.check(true);await flush();assert.equal(calls,7);const before=status;
  monitor.dispose();queue.shift().resolve({storage:true,ai:true});await stopped;assert.deepEqual(status,before);
});
