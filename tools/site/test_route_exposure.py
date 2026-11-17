import json
import re
import shutil
import subprocess
import unittest
from pathlib import Path

from tools.site import server
from tools.traffic import routes

PAGE = Path(__file__).with_name("route-exposure.js")


class RouteEndpointTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which("node"), "Node needed for script-load failure check")
    def test_missing_script_replaces_loading_with_recovery_message(self):
        html = PAGE.with_name("traffic.html").read_text()
        handler = re.search(r'<script src="/assets/route-exposure.js"[^>]*onerror="([^"]+)"', html)[1]
        script = "const node={textContent:'Loading route evidence…'}; global.document={getElementById:()=>node};\n" + handler
        script += "\nrequire('node:assert/strict').match(node.textContent, /Restart the local tools server/);"
        result = subprocess.run(["node", "-e", script], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_asset_served_and_path_traversal_rejected_without_socket(self):
        handler = object.__new__(server.make_handler([]))
        handler.path = "/assets/route-exposure.js"
        status, content_type, body = handler._route()
        self.assertEqual(status, 200)
        self.assertIn("javascript", content_type)
        self.assertEqual(body, PAGE.read_bytes())
        handler.path = "/assets/../README.md"
        self.assertEqual(handler._route()[0], 404)

    @unittest.skipUnless(routes.EVALUATOR.is_file(), "Build a4_export_audit first")
    def test_saved_route_endpoint_and_real_browser_panel_logic(self):
        handler = object.__new__(server.make_handler([routes.ROOT / "runs"]))
        handler.path = "/api/route-exposure"
        status, _, body = handler._route()
        self.assertEqual(status, 200)
        data = json.loads(body)
        self.assertTrue(data["rounds"])
        self.assertFalse([r for r in data["rounds"] if "error" in r])
        if not shutil.which("node"):
            self.skipTest("Node needed for panel interactions")
        script = r'''
const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const data=JSON.parse(fs.readFileSync(0,'utf8'));
class Element {
  constructor(tag){this.tag=tag;this.children=[];this.attrs={};this.value='';this.style={};}
  setAttribute(k,v){this.attrs[k]=v;}
  append(...children){this.children.push(...children);}
  replaceChildren(...children){this.children=children;}
  get text(){return (this.textContent||'')+this.children.map(c=>c instanceof Element?c.text:String(c)).join(' ');}
}
const elements={'world':new Element('select'),'round':new Element('select'),'route-exposure-body':new Element('div')};
elements.world.value='1';elements.round.value='2';
global.window={};
global.document={getElementById:id=>elements[id],createElement:tag=>new Element(tag),createElementNS:(_,tag)=>new Element(tag)};
global.fetch=async url=>{assert.equal(url,'/api/route-exposure');return {ok:true,json:async()=>data};};
vm.runInThisContext(fs.readFileSync(process.argv[1],'utf8'));
const all=(node,keep)=>[...(keep(node)?[node]:[]),...node.children.filter(c=>c instanceof Element).flatMap(c=>all(c,keep))];
setImmediate(()=>{
  const root=elements['route-exposure-body'];
  assert.match(root.text,/Routes we expose/);assert.match(root.text,/Repository policy/);
  const field=label=>all(root,e=>e.attrs['aria-label']===label)[0];
  field('Route neighbour').onchange({target:{value:'10'}});
  assert.match(root.text,/LAN Lords/);
  field('Transit scenario').onchange({target:{value:'customer'}});
  assert.match(root.text,/We are the provider/);
  field('Transit scenario').onchange({target:{value:'provider'}});
  assert.match(root.text,/We are the customer/);
  field('Transit scenario').onchange({target:{value:'peer'}});
  field('Intended export destinations').value='5';
  all(root,e=>e.tag==='button'&&e.text==='Compare my intended set')[0].onclick();
  assert.match(root.text,/Outside intended set/);
  const dest=all(root,e=>e.tag==='button'&&!e.disabled&&e.text==='AS5')[0];dest.onclick();
  assert.match(root.text,/Potential packets: AS10 → AS5/);
  assert.throws(()=>window.RouteExposure.intended('5, nope'),/positive AS/);
  window.RouteExposure.select(2,2);
  assert.match(root.text,/W2 · route evidence R2/);
  assert.match(root.text,/held|Withhold/);
});
'''
        result = subprocess.run(["node", "-e", script, str(PAGE)], input=body.decode(), text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
