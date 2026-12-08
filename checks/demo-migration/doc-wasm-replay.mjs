// Replay the same DOM-stage commands and public liuli_web input events on both WASM modules.
// The frame is assembled from bands exactly as a display host receives them.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '../..');
const site = process.argv.includes('--site');
const option = name => process.argv.find(arg => arg.startsWith('--' + name + '='))?.split('=')[1];
const selected = option('scenes')?.split(',');
const includes = scene => !selected || selected.includes(scene);
const results = process.env.LIULI_DOC_REPLAY_RESULTS ?? path.join(path.dirname(fileURLToPath(import.meta.url)), 'results');
const tableRows = process.env.LIULI_DOC_TABLE_ROWS === '1';
const artifact = site ? fs.readFileSync(path.join(root,'docs/assets/liuli-wasm.js')) : null;
const siteBytes = artifact ? Buffer.from(artifact.toString('utf8').match(/^window\.LIULI_WASM_B64 = "([A-Za-z0-9+/=]+)";\n$/)[1],'base64') : null;
const full = fs.readFileSync(path.join(process.argv[2],'full.wasm'));
const routed = siteBytes ?? fs.readFileSync(path.join(process.argv[2],'routed.wasm'));
const modules = await Promise.all([full,routed].map(bytes => WebAssembly.compile(bytes)));
const dims = [[320,200], [320,200], [240,240], [256,144], [128,64], [128,64], [296,152]];
const names = ('hero button switch slider knob dropdown spin segments datetime calendar ime rich gauge chart wave table tabs menu hmi overlays qr transaction layout scroll focus themes mono animation fonts layers dma').split(' ');
const stage = {
    button: [[1,3],[2,1]], slider: [[1,47],[2,4300],[1,48]], knob: [[1,47],[2,34],[1,48]],
    spin: [[1,1],[2,1],[1,-1]], chart: [[2,3],[1,2],[2,6]], wave: [[1,0],[1,1]],
    table: [[1,0],[1,1],[2,32]], menu: [[2,1],[1,1],[2,2]], hero: [[2,1],[2,2]],
    mono: [[2,1],[92,0],[92,2]], qr: [[1,1],[2,0]], transaction: [[2,5],[1,1],[2,7]],
    themes: [[1,4],[2,1]], overlays: [[1,2],[1,0]], animation: [[1,3],[2,1]],
    fonts: [[1,1],[1,0]], layers: [[1,20],[2,0]], dma: [[1,1],[1,3],[1,-1]]
};
function host(module, scene, profile, width, height) {
    let instance, active, bands = 0, invert = null;
    const frame = new Uint16Array(width * height), queue = [];
    const rects = new Map();
    let inputText = new Uint8Array();
    const imports = {
        liuli_test: { bounds: (key,x,y,w,h) => rects.set(key,{x,y,w,h}) },
        liuli_doc: {
            doc_scene: () => scene, doc_profile: () => profile,
            doc_has_cmd: () => Number(queue.length > 0),
            doc_cmd_id: () => { active = queue.shift(); return active[0]; },
            doc_cmd_arg: () => active[1],
            doc_mono_invert: (x,y,w,h) => { invert = w > 0 && h > 0 ? [x,y,w,h].join('/') : null; }
        },
        liuli_web: {
            band(x,y,w,h,ptr) {
                assert(x >= 0 && y >= 0 && x + w <= width && y + h <= height);
                const src = new Uint16Array(instance.exports.memory.buffer, ptr, w * h);
                for (let row = 0; row < h; row++) frame.set(src.subarray(row*w,(row+1)*w), (y+row)*width+x);
                bands++;
            },
            report(ptr,len) {
                throw new Error(names[scene] + '@' + profile + ': ' + new TextDecoder().decode(new Uint8Array(instance.exports.memory.buffer,ptr,len)));
            },
            copy_text(ptr,len) {
                assert.equal(len,inputText.length);
                new Uint8Array(instance.exports.memory.buffer,ptr,len).set(inputText);
            }
        }
    };
    instance = new WebAssembly.Instance(module, imports);
    assert.equal(instance.exports.liuli_web_mount_v1(width,height), 1);
    return { frame, queue, rects, setText: bytes => { inputText=bytes; }, ex: instance.exports, bands: () => bands, invert: () => invert };
}
// Exercise the plotted left edge in its own session so the historical input trace stays reproducible.
{
    const [reference, subject] = modules.map(m => host(m, names.indexOf('chart'), 2, 240, 240));
    const drive = (kind, x, y, now, commands = []) => {
        for (const h of [reference, subject]) {
            h.queue.push(...commands);
            assert.notEqual(h.ex.liuli_web_event(kind, 0, x, y, now), -2);
        }
        assert(Buffer.from(reference.frame.buffer).equals(Buffer.from(subject.frame.buffer)));
    };
    drive(21, 0, 0, 0);
    const r = reference.rects.get(101);
    assert(r && r.w >= 110);
    const x = r.x + 32, y = r.y + (r.h >> 1);
    drive(0, 0, 0, 41, [[1,0],[2,6]]);
    drive(1, x, y, 82);
    const atFirstSample = subject.frame.slice();
    drive(0, 0, 0, 123, [[2,0]]);
    assert(subject.frame.every((pixel, i) => pixel === atFirstSample[i]), 'touching the first plotted sample must select index 0');
    reference.ex.liuli_web_drop();
    subject.ex.liuli_web_drop();
}
const rows = ['scene,profile,width,height,event,value,x,y,time_ms,stage_commands,text_utf8_hex,full_builds,routed_builds,full_bands,routed_bands,changed_pixels,rgb565_sha256,invert'];
const proven = new Set(), restored = new Set();
for (const [profile,[width,height]] of dims.entries()) {
    for (const [id,scene] of names.entries()) {
        if (!includes(scene)) continue;
        const [a,c] = modules.map(m => host(m,id,profile,width,height));
        let ms = 0;
        function event(kind, value=0, x=0, y=0, commands=[], inputText='') {
            const inputBytes=Buffer.from(inputText,'utf8');
            const previous = c.frame.slice();
            const before = [a,c].map(h => [(h.ex.doc_views?.() ?? 0),h.bands()]);
            for (const h of [a,c]) {
                h.queue.push(...commands);
                h.setText(inputBytes);
                assert.notEqual(h.ex.liuli_web_event(kind,value,x,y,ms), -2);
            }
            const counts=[a,c].map((h,i)=>[(h.ex.doc_views?.() ?? 0)-before[i][0],h.bands()-before[i][1]]);
            const buf=h=>Buffer.from(h.frame.buffer);
            assert(buf(a).equals(buf(c)), JSON.stringify({scene,profile,kind,value,x,y,ms,commands,counts,firstDiff:a.frame.findIndex((v,i)=>v!==c.frame[i])}));
            assert.equal(a.invert(),c.invert());
            let changed = 0;
            for (let i=0;i<previous.length;i++) if (previous[i] !== c.frame[i]) changed++;
            if (counts[0][0] > 0 && counts[1][0] === 0 && changed > 0) proven.add(scene);
            rows.push([scene,profile,width,height,kind,value,x,y,ms,commands.map(pair=>pair.join('/')).join('|'),inputBytes.toString('hex'),counts[0][0],counts[1][0],counts[0][1],counts[1][1],changed,createHash('sha256').update(buf(c)).digest('hex'),c.invert()??''].join(','));
            ms += 41;
        }
        event(21);
        for (const cmd of stage[scene] ?? []) event(0,0,0,0,[cmd]);
        if (scene==='knob' || scene==='slider') event(0,0,0,0,[[1,54],[2,scene==='knob'?39:4500],[1,55]]);
        if (scene==='knob' || scene==='slider') {
            const before = c.ex.doc_views?.();
            event(0,0,0,0,[[1,70],[1,55]]);
            if (!site && c.ex.doc_views() === before) restored.add(scene);
        }
        if (tableRows && scene === 'table') {
            event(0,0,0,0,[[1,0]]);
            for (const key of [300,316,332,316]) {
                const r = a.rects.get(key);
                if (!r || r.w === 0 || r.h === 0) continue;
                const x = r.x + (r.w >> 1), y = r.y + (r.h >> 1);
                if (x < 0 || y < 0 || x >= width || y >= height) continue;
                event(1,0,x,y); event(3,0,x,y);
            }
        }
        // Use raw touch and encoder input on every scene, including those without external controls.
        event(1,0,width>>2,height>>1);
        event(2,0,(width>>2)+8,(height>>1)+3);
        event(2,0,(width>>2)+16,(height>>1)+4);
        event(3,0,(width>>2)+16,(height>>1)+4);
        event(7); event(14,1); event(12); event(0); event(13); event(0);
        const targets = {
            button:[109,101], switch:[101,103,105], slider:[101,103,104], knob:[110,111],
            dropdown:[120], spin:[100], segments:[101,102,103], datetime:[104], calendar:[100],
            ime:[101,102,103,105,106,107], rich:[101], chart:[101], gauge:[101], hmi:[250], transaction:[101,102],
            focus:[101,102,103], themes:[113], layers:[103], dma:[102]
        };
        for (const key of targets[scene] ?? []) {
            const r = a.rects.get(key);
            if (!r || r.w === 0 || r.h === 0) continue;
            const x = r.x + Math.floor(r.w / 2), y = r.y + Math.floor(r.h / 2);
            if (x < 0 || y < 0 || x >= width || y >= height) continue;
            const move = Math.min(x+Math.max(3, r.w>>3),width-1);
            event(1,0,x,y); event(2,0,move,y); event(3,0,move,y);
            if (scene==='ime' && key===101) {
                for (const [kind,text] of [[15,'liu'],[16,'琉璃'],[19,''],[18,''],[17,'']]) {
                    event(kind,Buffer.byteLength(text),0,0,[],text);
                }
            }
            event(14,1); event(12); event(0);
        }
        a.ex.liuli_web_drop(); c.ex.liuli_web_drop();
    }
}
if (selected) assert(selected.every(scene => names.includes(scene)), 'unknown scene filter');
const frames = option('frames');
if (frames) fs.writeFileSync(frames, rows.join('\n')+'\n');
if (site) {
    const hash = bytes => createHash('sha256').update(bytes).digest('hex');
    const output = path.join(results,'doc-wasm-artifact.tsv');
    const summary = 'rgb565_frames\twasm_bytes\twasm_sha256\tsite_asset_sha256\n' +
        [rows.length-1,siteBytes.length,hash(siteBytes),hash(artifact)].join('\t')+'\n';
    assert(!WebAssembly.Module.exports(modules[1]).some(e=>e.name==='doc_views'));
    fs.writeFileSync(output,summary);
    console.log(summary.trim());
} else {
    for (const name of ['slider','knob'].filter(includes)) assert(restored.has(name),name+' restored in one batch');
    for (const name of ['knob','slider','spin','transaction'].filter(includes)) assert(proven.has(name), name+' has no visible local update');
    if (tableRows && includes('table')) assert(proven.has('table'), 'table selection must produce a visible local change');
    const output = path.join(results, 'doc-wasm.csv');
    if (!selected) fs.writeFileSync(output, rows.join('\n')+'\n');
    console.log(rows.length-1+' identical RGB565 frames; visible updates without building the page: '+[...proven].join(', '));
}
