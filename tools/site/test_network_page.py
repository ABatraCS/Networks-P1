"""Network graph calculations and local-only page contract."""
import re
import shutil
import subprocess
import unittest
from pathlib import Path

PAGE=Path(__file__).with_name('network.html')


class NetworkPageTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which('node'), 'Node needed for detail panel tests')
    def test_switch_details_render_destinations_reasons_and_unknowns(self):
        script = re.search(r'<script>(.*?)</script>', PAGE.read_text(), re.S)[1].split("$('world').onchange")[0]
        checks = r'''
const assert=require('node:assert/strict');
class Element {
 constructor(tag){this.tag=tag;this.children=[];this.textContent='';}
 append(...children){this.children.push(...children);}
 replaceChildren(...children){this.children=children;}
}
const panel=new Element('aside');
global.document={getElementById:()=>panel,createElement:tag=>new Element(tag),querySelectorAll:()=>[]};
const node={label:'Switch 51',kind:'switch',drop_count:4,drops:{QueueFull:2,Policy:2},
 raw_drop_count:104,intentional_tier1_drop_count:100,intentional_tier1_drops:{Web:100},
 drop_destinations:[{ip:'10.6.130.1',as_id:6,team:'Partner <test>',endpoint_class:'Video',role:'home',town:'east',count:3,reasons:{QueueFull:2,Policy:1}},
 {ip:null,as_id:null,count:1,reasons:{Policy:1}}]};
showNode({label:node.label,drops:4,nodes:[node]},{});
const text=n=>[n.textContent,...n.children.map(text)].join('\n');
const rendered=text(panel);
for(const expected of ['Where dropped packets were headed','AS 6 · Partner <test>','Video home · east','10.6.130.1 · 3 dropped packets','QueueFull','Other / unknown policy','Unknown destination','No matching packet snapshot · 1 dropped packets','100 inferred Tier-1 cost drops excluded'])assert.ok(rendered.includes(expected),expected);
assert.equal(dropDestinationLabel({ip:'1.2.3.4',as_id:null}),'1.2.3.4');
node.drop_count=0;node.drops={};node.drop_destinations=[];
showNode({label:node.label,drops:0,nodes:[node]},{});
assert.ok(!text(panel).includes('Where dropped packets were headed'));
'''
        subprocess.run(['node', '-e', script+'\n'+checks], check=True, capture_output=True, text=True)

    def test_local_api_and_error_display(self):
        page=PAGE.read_text()
        self.assertIn('fetch("/api/network")',page)
        self.assertIn('await response.text()',page)
        self.assertIsNone(re.search(r'https?://',page))
        for name in ['graph','world','round','metric','interval','download','detail']:
            self.assertIn(f'id="{name}"',page)

    @unittest.skipUnless(shutil.which('node'),'Node needed for graph calculation tests')
    def test_peaks_and_graph_groups_preserve_links(self):
        script=re.search(r'<script>(.*?)</script>',PAGE.read_text(),re.S)[1].split('// ---- browser controls')[0]
        checks=r'''
const assert=require('node:assert/strict');
// Changing peak window must change the measured peak, not just its caption.
const d={bins_bytes:[100000,0,0,0,0,0,0,0,0,0],avg_mbps:.8,mb:.8};
const r={bin_s:.1,duration_s:1};
assert.equal(peak(d,r,.1),8);assert.equal(peak(d,r,.5),1.6);assert.equal(peak(d,r,1),.8);
// Partial last buckets divide by measured span and conserve volume.
const rates=rateBins([1000,1000,1000],.1,.25,.1);
assert.ok(Math.abs(rates[2]-.16)<1e-9);
assert.ok(Math.abs(rates[0]*.1+rates[1]*.1+rates[2]*.05-.024)<1e-9);
assert.equal(peak({bins_bytes:[0,0]},r,.1),0);
const round={...r,nodes:[
 {id:'s1',kind:'switch',own:true,number:51,label:'51',drop_count:2,raw_drop_count:102,intentional_tier1_drop_count:100},
 {id:'p1',kind:'switch',own:false,owner:6,label:'AS 6 · 61',drop_count:0},
 {id:'p2',kind:'switch',own:false,owner:6,label:'AS 6 · 62',drop_count:0},
 {id:'a1',kind:'app',own:true,ip:'10.5.1.1',drop_count:0},
 {id:'a2',kind:'app',own:true,ip:'10.5.2.1',drop_count:0}],
 links:[{id:1,a:'s1',b:'p1'},{id:2,a:'s1',b:'p2'},{id:3,a:'s1',b:'a1'},{id:4,a:'s1',b:'a2'}]};
const model=graphModel(round);
assert.equal(model.nodes.length,3);assert.equal(model.edges.length,2);
assert.deepEqual(model.edges.flatMap(e=>e.links.map(l=>l.id)).sort(),[1,2,3,4]);
assert.equal(model.nodes.reduce((s,n)=>s+n.drops,0),2);
// Graph badges must use the filtered count, while the raw count remains available in details.
assert.equal(model.nodes.find(n=>n.id==='s1').nodes[0].raw_drop_count,102);
state.interval=1;state.metric='util';assert.equal(linkMetric({directions:[d,d],capacity_bps:1000000},r),80);
'''
        subprocess.run(['node','-e',script+'\n'+checks],check=True,capture_output=True,text=True)


if __name__=='__main__': unittest.main()
