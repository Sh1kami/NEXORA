import test from 'node:test';
import assert from 'node:assert/strict';
import { pin, validateRc14Release, validateRc1Manifest } from './verify-rc14-preview-upgrade.mjs';
const validRelease=()=>({id:pin.release_id,tag_name:'v0.6.0-rc.14',prerelease:true,draft:false,assets:Object.entries(pin.assets).map(([name,[id,size,sha]])=>({name,id,size,digest:'sha256:'+sha,browser_download_url:'https://github.com/Sh1kami/NEXORA/releases/download/v0.6.0-rc.14/'+name}))});
const validManifest=()=>({version:'1.0.0-rc.1',output_schema:21,max_input_schema:21,minimum_updater:'0.5.0',minimum_windows_build:17763,obsolete:[]});
test('exact frozen RC14 metadata only',()=>{validateRc14Release(validRelease());
 for(const alter of [r=>r.id++,r=>r.draft=true,r=>r.prerelease=false,r=>r.tag_name='v0.6.0-rc.13',r=>r.assets[0].id++,r=>r.assets[0].size++,r=>r.assets[0].digest='sha256:'+'0'.repeat(64),r=>r.assets[0].browser_download_url='https://example.com/a',r=>r.assets.push(r.assets[0]),r=>r.assets.pop()]){const r=validRelease();alter(r);assert.throws(()=>validateRc14Release(r));}
});
test('RC1-only legacy schema and semantic version contract',()=>{validateRc1Manifest(validManifest());
 for(const [key,value] of [['version','1.0.0'],['version','1.0.0-rc.2'],['output_schema',22],['max_input_schema',22],['minimum_updater','1.0.0'],['minimum_windows_build',22000],['obsolete',['data']]])assert.throws(()=>validateRc1Manifest({...validManifest(),[key]:value}));
});
