#!/usr/bin/env python3
"""Login-specific controls using the existing grid/background model.
Side-flow numbering is immaterial: the detector uses TCP data, not seq IDs.
"""
import importlib.util
from pathlib import Path
spec=importlib.util.spec_from_file_location('traffic',Path(__file__).with_name('make-traffic-worlds.py'))
t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
out=t.ROOT/'worlds/login';out.mkdir(exist_ok=True)
worlds=[(row[2],row[3],row[4],row[5],t.PEER_PREFIX.get(row[0],t.LOGIN_PEER_PREFIX)) for row in t.WORLDS]
worlds += [
 (False,'Both directions stop: no inbound liveness',t.login(stop=18000)+t.plant('pause',app=t.LOGIN,at_ms=18000,for_ms=60000),'',t.LOGIN_PEER_PREFIX),
 (False,'Only two terminal silent seconds',t.login(stop=37000),'',t.LOGIN_PEER_PREFIX),
 (False,'Receiver never sent application data','', '',t.LOGIN_PEER_PREFIX),
]
answers='[[egg]]\nn = 32\nname = "Login application stop with live reverse traffic"\ncategory = "Customer"\n\n'
readme='# Login application-stop worlds\n\nGenerated with `scripts/make-login-worlds.py`. Grid and other observed failures\ncome from the traffic-world generator. Side flows are numbered in the kit;\nthis detector deliberately accepts numbered and unnumbered TCP. Reverse Login\ntraffic is a normal TCP app so the S8 endpoint sends real ACKs. These are\nlocal models, not the hidden grader. Each runs at loads 1, 1.25 and 1.5.\n\n'
n=0
for i,(on,desc,plants,extra,prefix) in enumerate(worlds,1):
 name=f'run{i:02}.toml'
 world=t.base(3200+i,f'login-{i}',desc,extra,prefix)+t.BACKGROUND+plants
 world+=f'[[egg]]\nn = 32\non = {str(on).lower()}\napp = {t.LOGIN_PEER}\n'
 (out/name).write_text(world)
 readme+=f'- `{name}` ({on}): {desc}.\n'
 for load in t.LOADS:
  n+=1;answers+=f'[[run]]\negg = 32\nrun = {n}\non = {str(on).lower()}\nload = {load}\nworld = "{name}"\n\n'
(out/'answers.toml').write_text(answers.rstrip()+'\n');(out/'README.md').write_text(readme)
