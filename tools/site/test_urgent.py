import copy
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

from tools.site import server, urgent


def fixture():
    seats=[dict(as_id=1,sector=0,slot=0,team="Us"),dict(as_id=2,sector=0,slot=1,team="Same"),
           dict(as_id=3,sector=0,slot=2,team="Other pass"),dict(as_id=4,sector=1,slot=0,team="Neighbour")]
    return dict(team="Us",as_of="2026-11-17T20:00:00Z",next_round=dict(n=4,cutoff="2026-11-19T16:00:00Z"),
                worlds={"1":dict(seat=seats[0],map=seats,neighbours=seats[1:])},agreements=[],agreement_files=[],offers=[])


def file(id, links, status="open", term=None, signed=False):
    return dict(id=id,world=1,file=f"file-{id}.wasm",links=links,status=status,in_force=term,
                parties_as_written=["U","S","O","N"],parties=[dict(team=t,signed=signed) for t in ["Us","Same","Other pass","Neighbour"]])


class LabelConflictTest(unittest.TestCase):
    def state(self, old_links, old_declined=None):
        state=fixture()
        old=dict(file(594,old_links,"signed",[3,3],True),rounds=1,renewal_declined_by=old_declined,proposer="Same",
                 parties_as_written=["BMO","Us"],parties=[dict(team="Same",signed=True),dict(team="Us",signed=True)])
        new=dict(file(2182,[["Us","Same","transit"]]),rounds=1,renewal_declined_by=None,proposer="Us",
                 terms=[["price","$/Mb","0.50",500000]],parties=[dict(team="Us",signed=True),dict(team="Same",signed=False)])
        state["agreement_files"]=[old,new]
        return state

    def test_old_peer_renewing_traps_new_open_transit(self):
        conflicts,_=urgent.label_conflicts(self.state([["BMO","Us","peer"]]))
        self.assertEqual(len(conflicts),1)
        c=conflicts[0]
        self.assertEqual((c["world"],c["partner"],c["new"]["id"],c["old"]["id"]),(1,"Same",2182,594))
        self.assertIn("Decline renewal of #594",c["action"])
        self.assertIn("only AFTER #2182 is signed by both",c["action"])
        self.assertIn("withdraw your offer of new #2182",c["action"])
        self.assertIn("label_conflicts",urgent.report(self.state([["BMO","Us","peer"]])))

    def test_mid_term_needs_cancellation_and_signed_new_sorts_first(self):
        state=self.state([["BMO","Us","peer"]]);state["agreement_files"][0]["in_force"]=[3,8]
        signed=dict(file(2190,[["Same","Us","transit"]],"signed",[4,4],True),rounds=1,renewal_declined_by=None,
                    parties=[dict(team="Us",signed=True),dict(team="Same",signed=True)])
        state["agreement_files"].append(signed)
        conflicts,_=urgent.label_conflicts(state)
        self.assertEqual([c["new"]["id"] for c in conflicts],[2190,2182])  # an older open offer holds no label yet
        self.assertIn("cancellation both sign",conflicts[0]["action"])

    def test_same_kind_is_not_a_label_conflict(self):
        conflicts,dbl=urgent.label_conflicts(self.state([["Us","BMO","transit"]]))
        self.assertEqual(conflicts,[])
        self.assertEqual([(c["new"]["id"],c["old"]["id"]) for c in dbl],[(2182,594)])

    def test_declined_old_renewal_is_shown_as_resolved(self):
        conflicts,_=urgent.label_conflicts(self.state([["BMO","Us","peer"]],old_declined="Us"))
        self.assertEqual(len(conflicts),1)
        self.assertTrue(conflicts[0]["resolved"])
        self.assertIn("Resolved",conflicts[0]["action"])

    def test_declined_and_withdrawn_files_are_ignored(self):
        state=self.state([["BMO","Us","peer"]]);state["agreement_files"][1]["status"]="withdrawn"
        self.assertEqual(urgent.label_conflicts(state),([],[]))


class PriorityTest(unittest.TestCase):
    def test_priority_order_sector_neighbours_backup(self):
        result=urgent.report(fixture())
        self.assertEqual([(g["priority"],g["status"]) for g in result["urgent"]],[(1,"missing"),(1,"missing"),(2,"missing"),(3,"missing")])
        self.assertEqual(result["urgent"][-1]["candidates"],["Other pass"])

    def test_signed_pending_joint_bid_and_backup_direction(self):
        state=fixture()
        state["agreement_files"]=[file(1,[["U","S","peer"]],"signed",[4,6],True),
                                  file(2,[["U","O","peer"]]),file(3,[],"signed",[4,9],True),
                                  file(4,[["N","U","backup"]],"signed",[4,6],True)]
        state["agreement_files"][1]["parties"][0]["signed"]=True
        result=urgent.report(state)
        self.assertEqual(len(result["covered"]),1)
        other=result["urgent"][0]
        self.assertEqual((other["partner"],other["status"]),("Other pass","pending"))
        self.assertFalse(other["pending"][0]["waiting_on_us"])
        self.assertEqual(result["urgent"][-1]["status"],"missing") # selling backup is not buying
        self.assertEqual({e["id"] for e in result["extras"]},{3,4})

    def test_pending_buy_backup_becomes_covered_once_active(self):
        state=fixture();state["agreement_files"]=[file(8,[["U","O","backup"]])]
        self.assertEqual(urgent.report(state)["urgent"][-1]["status"],"pending")
        state["agreement_files"][0].update(status="signed",in_force=[4,6])
        self.assertTrue(any(r["priority"]==3 for r in urgent.report(state)["covered"]))
        state["next_round"]["n"]=7
        self.assertEqual(urgent.report(state)["urgent"][-1]["status"],"missing")

    def test_extra_leg_of_a_multi_party_file_is_not_hidden(self):
        state=fixture();state["agreement_files"]=[file(8,[["U","S","peer"],["S","N","transit"]],"signed",[4,6],True)]
        result=urgent.report(state)
        self.assertEqual(len(result["covered"]),1)
        self.assertEqual([l["kind"] for l in result["extras"][0]["links"]],["transit"])

    def test_multiple_party_membership_is_not_a_link_and_future_term_is_not_coverage(self):
        state=fixture();state["agreement_files"]=[file(9,[["S","O","peer"]],"signed",[4,6],True),
                                                       file(10,[["U","S","peer"]],"signed",[5,7],True)]
        self.assertEqual(len(urgent.report(state)["urgent"]),4)

    def test_ordinary_transit_covers_sector_and_neighbours_in_both_directions_and_worlds(self):
        state=fixture()
        state["worlds"]["2"]=copy.deepcopy(state["worlds"]["1"])
        state["agreements"]=[dict(id=11,world=1,a="Us",b="Same",kind="transit",rounds=[3,5],declined=True)]
        state["agreement_files"]=[file(12,[["N","U","transit"]],"signed",[4,6],True)]
        state["agreement_files"].append({**file(13,[["S","U","transit"]],"signed",[4,6],True),"world":2})
        result=urgent.report(state)
        self.assertEqual([(r["world"],r["partner"],r["via"]) for r in result["covered"]],
                         [(1,"Same",["transit"]),(2,"Same",["transit"]),(1,"Neighbour",["transit"])])
        self.assertFalse(result["extras"])
        self.assertTrue(all(r["target"].startswith("Connect with") for r in result["covered"]))
        # Declined renewal retains current-term coverage, but not after the term.
        state["next_round"]["n"]=7
        self.assertFalse(urgent.report(state)["covered"])

    def test_pending_transit_is_pending_and_backup_does_not_cover_connectivity(self):
        state=fixture()
        state["agreement_files"]=[file(1,[["U","S","transit"]]),
                                  file(2,[["N","U","transit"]],term=[5,7]),
                                  file(3,[["U","O","backup"]],"signed",[4,6],True)]
        result=urgent.report(state)
        rows={r["partner"]:r for r in result["urgent"] if "partner" in r}
        self.assertEqual((rows["Same"]["status"],rows["Same"]["via"]),("pending",["transit"]))
        self.assertEqual(rows["Neighbour"]["status"],"missing")
        self.assertEqual(rows["Other pass"]["status"],"missing")
        self.assertEqual([r["priority"] for r in result["covered"]],[3])

    def test_worlds_sorted_by_priority_before_world_and_unclaimed_not_actionable(self):
        state=fixture();state["worlds"]["2"]=copy.deepcopy(state["worlds"]["1"])
        state["worlds"]["2"]["map"][1]["team"]=None
        result=urgent.report(state)
        priorities=[r["priority"] for r in result["urgent"]]
        self.assertEqual(priorities,sorted(priorities))
        self.assertTrue(any(r["status"]=="unavailable" for r in result["extras"]))


class CachePartnerTest(unittest.TestCase):
    def cache_state(self):
        state=fixture()
        state["worlds"]["1"]["hardware"]=[dict(key="shared_cache",state="installed at IXP 1")]
        bid=file(9,[],"signed",[4,9],True); bid["terms"]=[["bid","shared_cache"]]
        bid["parties"]=[dict(team="Us",signed=True),dict(team="Neighbour",signed=True)]
        state["agreement_files"]=[bid]
        return state

    def goal(self,result):
        return [g for g in result["urgent"]+result["covered"] if g["priority"]==4]

    def test_cache_partner_without_file_is_urgent(self):
        [g]=self.goal(urgent.report(self.cache_state()))
        self.assertEqual((g["partner"],g["status"]),("Neighbour","missing"))

    def test_cache_access_file_covers_and_is_not_an_extra(self):
        state=self.cache_state()
        f=file(10,[["N","U","peer"]],"signed",[4,4],True); f["terms"]=[["price","$/Mb","0.75",1],["cache_mb","Mb","120",1]]
        state["agreement_files"].append(f)
        result=urgent.report(state)
        [g]=self.goal(result)
        self.assertEqual((g["status"],g["via"]),("covered",["cache_access"]))
        self.assertNotIn(10,{e.get("id") for e in result["extras"]})

    def test_transit_bought_from_us_covers_but_sold_to_us_does_not(self):
        state=self.cache_state()
        state["agreement_files"].append(file(11,[["U","N","transit"]],"signed",[4,4],True))
        self.assertEqual(self.goal(urgent.report(state))[0]["status"],"missing")
        state["agreement_files"].append(file(12,[["N","U","transit"]]))
        self.assertEqual(self.goal(urgent.report(state))[0]["status"],"pending")


class RenewalTest(unittest.TestCase):
    def signed(self, id=1, links=None, term=None, rounds=1, **extra):
        return {**file(id,links or [["U","S","peer"]],"signed",term or [3,3],True),
                "rounds":rounds,"renewal_declined_by":None,**extra}

    def test_renewals_cover_peering_transit_and_buy_backup_without_new_signatures(self):
        for kind, legs, priority in [("peer",[["S","U","peer"]],1),
                                     ("transit",[["U","S","transit"]],1),
                                     ("transit",[["S","U","transit"]],1),
                                     ("backup",[["U","O","backup"]],3)]:
            with self.subTest(kind=kind,legs=legs):
                state=fixture();state["agreement_files"]=[self.signed(links=legs)]
                result=urgent.report(state)
                row=result["covered"][0]
                self.assertEqual((row["priority"],row["status"],row["renewal_only"]),(priority,"covered",True))
                self.assertEqual(row["active"],[])
                self.assertEqual(row["pending"],[])
                self.assertEqual(row["renewing"][0]["renewal"]["next_term"],[4,4])
                self.assertFalse(result["extras"])

    def test_decline_ends_renewal_but_does_not_cancel_current_term(self):
        state=fixture();f=self.signed(renewal_declined_by="Same");state["agreement_files"]=[f]
        result=urgent.report(state)
        self.assertFalse(result["covered"])
        self.assertEqual(result["urgent"][0]["ended"][0]["renewal"]["state"],"declined")
        self.assertEqual(result["renewals"][0]["declined_by"],"Same")
        f["in_force"]=[3,4]
        self.assertEqual(len(urgent.report(state)["covered"]),1)
        self.assertEqual(urgent.report(state)["renewals"][0]["state"],"in term")

    def test_declined_transit_remains_visible_even_when_peering_covers_partner(self):
        state=fixture();state["agreement_files"]=[self.signed(links=[["S","U","transit"]],renewal_declined_by="Same"),
                                                 self.signed(id=2,term=[3,5],rounds=3)]
        result=urgent.report(state)
        self.assertEqual(result["covered"][0]["via"],["peer"])
        self.assertEqual(result["renewals"][0]["state"],"declined")

    def test_old_forms_and_unsigned_withdrawn_files_never_auto_renew(self):
        state=fixture();state["agreements"]=[dict(id=11,world=1,a="Us",b="Same",kind="peer",rounds=[1,3],declined=False)]
        for status in ["open","lapsed","declined","withdrawn"]:
            state["agreement_files"]=[self.signed(status=status)]
            self.assertFalse(urgent.report(state)["covered"])
        self.assertEqual(urgent.report(state)["urgent"][0]["ended"][0]["source"],"old form")

    def test_missing_renewal_evidence_is_unknown_and_withdrawal_request_is_not_cancellation(self):
        state=fixture();f=self.signed();state["agreement_files"]=[f]
        del f["renewal_declined_by"]
        self.assertFalse(urgent.report(state)["covered"])
        self.assertEqual(urgent.report(state)["renewals"][0]["state"],"unknown")
        f.update(renewal_declined_by=None,withdraw_asked="Us")
        result=urgent.report(state)
        self.assertEqual(len(result["covered"]),1)
        self.assertEqual(result["renewals"][0]["withdrawal_requested_by"],"Us")
        f.update(in_force=[3,5],ends_before=4)
        self.assertFalse(urgent.report(state)["covered"])

    def test_cycle_boundaries_and_season_end(self):
        f=self.signed(term=[3,4],rounds=2)
        self.assertEqual(urgent.renewal(f,2)["state"],"future")
        self.assertEqual(urgent.renewal(f,4)["state"],"in term")
        self.assertEqual(urgent.renewal(f,5)["next_term"],[5,6])
        self.assertEqual(urgent.renewal(f,8)["next_term"],[7,8])
        self.assertEqual(urgent.renewal(f,9)["next_term"],[9,9])
        self.assertEqual(urgent.renewal(f,10)["state"],"ended")
        self.assertEqual(urgent.renewal(self.signed(term=[4,9],rounds=3),4)["state"],"in term")
        for invalid in [None,0,4,"1",True]:
            f["rounds"]=invalid
            self.assertEqual(urgent.renewal(f,5)["state"],"unknown")


class LiveTest(unittest.TestCase):
    def test_one_read_per_check_rate_limit_and_failed_refresh_not_live(self):
        clock=Mock(return_value=0);reader=Mock(return_value=fixture())
        check=urgent.LiveCheck([],reader,clock)
        status,data=check.get();self.assertEqual(status,200);self.assertTrue(data["live"])
        clock.return_value=1
        self.assertEqual(check.get()[0],429);self.assertEqual(reader.call_count,1)
        clock.return_value=6;reader.side_effect=ValueError("offline")
        status,data=check.get();self.assertEqual(status,503);self.assertFalse(data["live"])
        self.assertEqual(data["report"]["as_of"],fixture()["as_of"])

    def test_missing_key_reported_by_harness_keeps_fallback_explicit(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp,"state.json").write_text(json.dumps(fixture()))
            with patch.dict(os.environ,{},clear=True),patch.object(urgent.subprocess,"run") as run:
                run.return_value=Mock(returncode=1,stderr="NA4_KEY is not set or invalid.")
                status,data=urgent.LiveCheck([Path(tmp)]).get()
                run.assert_called_once()
        self.assertEqual(status,503);self.assertFalse(data["live"])
        self.assertIn("NA4_KEY",data["error"]);self.assertIsNotNone(data["report"])

    def test_reader_invokes_only_na4_state_and_never_exposes_stderr(self):
        with patch.dict(os.environ,{"NA4_KEY":"na4_test_fixture"}),patch.object(urgent.subprocess,"run") as run:
            run.return_value=Mock(returncode=0,stdout=json.dumps(fixture()))
            self.assertEqual(urgent.read_live()["team"],"Us")
            args=run.call_args.args[0]
            self.assertEqual(args,[urgent.sys.executable,str(urgent.ROOT/"harness/tools/na4.py"),"state"])
            run.return_value=Mock(returncode=1,stderr="private diagnostic")
            with self.assertRaisesRegex(ValueError,"read-only API request failed"):
                urgent.read_live()

    def test_local_endpoint_uses_live_reader(self):
        with patch.object(urgent,"read_live",return_value=fixture()) as reader:
            handler=object.__new__(server.make_handler([]));handler.path="/api/urgent"
            status,_,body=handler._route()
            self.assertEqual(status,200);self.assertTrue(json.loads(body)["live"])
            reader.assert_called_once_with()


@unittest.skipUnless(shutil.which("node"),"Node needed for UI interactions")
class UrgentPageTest(unittest.TestCase):
    def test_live_success_then_failure_keeps_stale_label_and_refresh_is_manual(self):
        page=Path(__file__).with_name("urgent.html").read_text()
        script=re.search(r"<script>(.*?)</script>",page,re.S)[1]
        state=fixture()
        state["agreement_files"]=[file(1,[["U","S","transit"]],"signed",[4,6],True),
                                  file(2,[["N","U","transit"]]),
                                  {**file(3,[["U","O","backup"]],"signed",[3,3],True),"rounds":1,"renewal_declined_by":None},
                                  {**file(4,[["U","S","transit"]],"signed",[3,3],True),"rounds":1,"renewal_declined_by":"Same"}]
        setup=r'''
const assert=require('node:assert/strict');
class Element{constructor(){this.children=[];this.value='';}setAttribute(){}append(...xs){this.children.push(...xs)}replaceChildren(...xs){this.children=xs;this.textContent=''}get text(){return (this.textContent||'')+this.children.map(x=>x instanceof Element?x.text:x).join(' ')}}
const elements=Object.fromEntries(['refresh','world','freshness','summary','labels','priorities','covered-title','covered','extras-title','extras','renewals-title','renewals'].map(id=>[id,new Element()]));
global.document={getElementById:id=>elements[id],createElement:()=>new Element()};
let calls=0;
global.fetch=async(url,opts)=>{assert.equal(url,'/api/urgent');assert.equal(opts.cache,'no-store');calls++;return {text:async()=>JSON.stringify(calls===1?{live:true,report:REPORT}:{live:false,error:'API offline',report:REPORT})};};
global.setInterval=()=>{throw Error('No polling allowed')};
'''.replace("REPORT",json.dumps(urgent.report(state)))
        checks=r'''
setImmediate(async()=>{
 assert.equal(calls,1);assert.match(elements.freshness.text,/Live API check succeeded/);
 assert.match(elements.priorities.text,/Priority 1/);assert.match(elements.summary.text,/1 missing/);
 assert.match(elements.covered.text,/covered by transit/);
 assert.match(elements.covered.text,/covered · renewal expected/);
 assert.match(elements.renewals.text,/Auto-renewal expected for R4–4/);
 assert.match(elements.renewals.text,/Renewal declined by Same/);
 assert.match(elements.summary.text,/1 by expected renewal/);
 assert.match(elements.priorities.text,/pending transit/);
 assert.doesNotMatch(elements.covered.text,/does not satisfy the peering target/);
 elements.world.onchange({target:{value:'1'}});assert.equal(calls,1);
 await elements.refresh.onclick();assert.equal(calls,2);
 assert.match(elements.freshness.text,/Live check failed/);assert.match(elements.summary.text,/saved data only/);
});
'''
        result=subprocess.run(["node","-e",setup+script+checks],text=True,capture_output=True)
        self.assertEqual(result.returncode,0,result.stderr)


if __name__=="__main__":unittest.main()
