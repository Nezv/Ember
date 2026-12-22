import json
import tempfile
from pathlib import Path
from datetime import datetime, timezone
import threading
import unittest
from unittest.mock import patch, Mock
from urllib.request import Request, urlopen
from urllib.error import HTTPError
import bridge


class BridgeTests(unittest.TestCase):
    def setUp(self):
        server = bridge.ThreadingHTTPServer(("127.0.0.1", 0), bridge.Handler)
        server.auth = b"Bearer test"
        self.url = f"http://127.0.0.1:{server.server_port}"
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        import tempfile
        self.tmp=tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patcher = patch.object(bridge.jobs,"DB",bridge.Path(self.tmp.name)/"state.sqlite3")
        patcher.start()
        self.addCleanup(patcher.stop)
        bridge.chat.init()

    def post(self, path, auth="Bearer test", **payload):
        req = Request(self.url+path, json.dumps(payload).encode(), {"Authorization":auth})
        with urlopen(req, timeout=3) as response:
            return json.load(response)

    @patch.object(bridge, "call")
    def test_access(self, call):
        for path, auth, code in [("/chat","",401),("/spawn","Bearer test",404)]:
            with self.assertRaises(HTTPError) as error:
                self.post(path, auth)
            self.assertEqual(error.exception.code,code)
        call.assert_not_called()

    def test_target(self):
        with self.assertRaises(HTTPError):
            self.post("/send", role="other",message="$dispatch unsafe")
        self.assertEqual(bridge.jobs.recent(),[])
        self.post("/config",choice="neon",effort="low")
        self.assertEqual(self.post("/chat")["choice"],"neon")
        self.assertEqual(self.post("/chat",role="Evaluator")["choice"],"sonnet")

    def handoff(self,message,responses,**payload):
        import time
        with patch.object(bridge.chat,"complete",side_effect=responses) as model:
            result=self.post("/send",message=message,**payload)
            self.assertIn("turn",result)
            for _ in range(100):
                state=self.post("/chat",**payload)
                if not state["busy"]:
                    return state["messages"][-1]["body"],model
                time.sleep(.02)
        self.fail("Orchestrator did not finish")

    @staticmethod
    def assignment(**values):
        w=dict(provider="claude",project="active",title="Navigation",model="sonnet",
               effort="medium",brief="Implement only navigation. Check Android back handling.",target="new")
        return dict(w,**values)

    @staticmethod
    def plan(*workers):
        return json.dumps(dict(tool="dispatch",reply="I split the requested changes by ownership.",workers=workers))

    def test_dispatch_explicit(self):
        self.handoff("Remember the header constraints.",["Understood"])
        msg="$dispatch\n\nI need changes to Android Workstation vs Ember, 2-3 Sonnets on Med can cover this.\n\n1. Top tabs\n2. Images"
        reply,model=self.handoff(msg,[self.plan(self.assignment(),self.assignment(
            title="Pictures",brief="Render Markdown images only. Verify image previews."))])
        self.assertIn("Remember the header constraints.",model.call_args.args[1])
        self.assertIn("2-3 Sonnets on Med",model.call_args.args[1])
        self.assertIn("Queued",reply)
        rows=bridge.jobs.recent()
        self.assertEqual([(j["model"],j["effort"]) for j in rows],[("sonnet","medium")]*2)
        self.assertTrue(all(j["brief"] not in msg for j in rows))
        self.assertEqual(len(set(j["brief"] for j in rows)),2)

    def test_no_blind_fallback(self):
        for message,answer in [
            ("$dispatch 2-3 Sonnets on Med",self.plan(self.assignment())),
            ("$dispatch 2 Sonnets on Med",self.plan(self.assignment(),self.assignment(model="opus"))),
            ("$dispatch inspect Android",self.plan(self.assignment(model="opus"))),
            ("$dispatch to chat #42",self.plan(self.assignment())),
            ("$dispatch to #42",self.plan(self.assignment())),
            ("$dispatch 2 Sonnets on Med",self.plan(self.assignment(effort="high"),self.assignment(brief="Other"))),
            ("$dispatch [provider=claude model=sonnet effort=medium] fix tabs",self.plan(self.assignment(brief="fix tabs"))),
            ("$dispatch", "Which deliverable?"),
            ("$dispatch evaluate", '{"tool":"dispatch",'),
            ("Can you explain?",self.plan(self.assignment())),
            ("$plan inspect",self.plan(self.assignment())),
        ]:
            self.handoff(message,[answer])
            self.assertFalse(bridge.jobs.recent(),message)
        with self.assertRaises(HTTPError):
            self.post("/send",role="Evaluator",message="$dispatch gemini review")

    def test_existing_chat(self):
        status=dict(id=101,number=42,title="Navigation",project=str(bridge.jobs.DEFAULT_CWD),
                    account="main",state="idle",busy=False,running=True,model="sonnet",effort="medium")
        listing=json.dumps([status,dict(status,id=42,number=101)])
        with patch.object(bridge,"call",return_value=listing):
            self.handoff("$dispatch chat #42 fix navigation",['{"tool":"list_threads"}',
                         self.plan(self.assignment(target=42))])
            self.assertFalse(bridge.jobs.recent())
            self.handoff("$dispatch chat #42 fix navigation",['{"tool":"list_threads"}',
                         self.plan(self.assignment(target=101))])
        row=bridge.jobs.recent()[0]
        with patch.object(bridge,"call",return_value=json.dumps(dict(status,busy=True))) as call:
            with self.assertRaises(RuntimeError):
                bridge.jobs.run(row,row["id"])
            call.assert_called_once_with("thread_status",thread_id=101)
        with patch.object(bridge,"call",side_effect=[json.dumps(status),"Sent",json.dumps(status),
                          '{"lastMessage":"Done"}']) as call, patch.object(bridge.jobs.time,"sleep"):
            bridge.jobs.run(row,row["id"])
            self.assertEqual(call.call_args_list[1].args,("send_to_thread",))
            self.assertEqual(call.call_args_list[1].kwargs["thread_id"],101)
            self.assertNotIn("spawn_thread",[c.args[0] for c in call.call_args_list])

    def test_stop_during_planning(self):
        import time
        started=threading.Event()
        release=threading.Event()
        finished=threading.Event()
        def slow(*args):
            started.set()
            release.wait(3)
            finished.set()
            return self.plan(self.assignment())
        with patch.object(bridge.chat,"complete",side_effect=slow):
            self.post("/send",message="$dispatch sonnet navigation")
            self.assertTrue(started.wait(2))
            self.post("/interrupt")
            release.set()
            self.assertTrue(finished.wait(2))
            time.sleep(.05)
            self.assertFalse(bridge.jobs.recent())
            self.assertEqual(self.post("/chat")["messages"][-1]["body"],"Stopped")

    def test_parallel_slots(self):
        jobs=bridge.jobs
        def row(number,name):
            return dict(id=number,cwd=self.tmp.name,owned_files=json.dumps([name]))
        acquired=threading.Event()
        def contender():
            with jobs.writer_slot(row(3,"a.kt")):
                acquired.set()
        with jobs.writer_slot(row(1,"A.kt")):
            with jobs.writer_slot(row(2,"B.kt")):
                other=threading.Thread(target=contender,daemon=True)
                other.start()
                self.assertFalse(acquired.wait(.1))
        self.assertTrue(acquired.wait(1))
        other.join(1)

    def test_exact_model_sent_to_ember(self):
        self.handoff("$dispatch Sonnet Med review header",[self.plan(self.assignment())])
        job=bridge.jobs.recent()[0]
        with patch.object(bridge,"call",side_effect=['{"threadId":23}', '{"busy":false,"state":"done"}',
                          '{"lastMessage":"Done"}']) as call,patch.object(bridge.jobs.time,"sleep"):
            bridge.jobs.run(job,job["id"])
            sent=call.call_args_list[0]
            self.assertEqual(sent.args,("spawn_thread",))
            self.assertEqual((sent.kwargs["model"],sent.kwargs["effort"]),("sonnet","medium"))
            self.assertNotIn("$dispatch",sent.kwargs["task"])
            with bridge.jobs.connect() as db:
                self.assertIsNone(db.execute("SELECT 1 FROM ember_threads WHERE thread_id=23").fetchone())

    def test_batch_rollback(self):
        reply,_=self.handoff("$dispatch 2 Sonnets on Med",[self.plan(
            self.assignment(),self.assignment(brief="Test the settings page.",account="invalid"))])
        self.assertIn("Nothing queued",reply)
        self.assertFalse(bridge.jobs.recent())

    def test_fallback(self):
        c=bridge.chat
        self.assertEqual(c.parse_weekly("Gemini Models\tWeekly Limit Remaining\t62%\tdate"),62)
        self.assertIsNone(c.parse_weekly("Claude and GPT models Weekly Limit Remaining 72%"))
        self.assertEqual(c.route("auto",80),"neon")
        self.assertEqual(c.route("auto",79.9),"sonnet")
        self.assertEqual(c.route("neon",40),"neon")
        self.assertEqual(c.route("sonnet",100),"sonnet")

    def test_journal(self):
        import time
        def wait():
            for _ in range(100):
                snapshot=self.post("/chat")
                if not snapshot["busy"]:
                    return snapshot["messages"]
                time.sleep(.01)
            self.fail("Pending turn")
        with patch.object(bridge.chat,"complete",return_value="Answer") as model:
            self.post("/config",choice="sonnet")
            self.post("/send",message="Can you possibly give context of their discussions")
            wait()
            self.post("/send",message="$plan a dashboard")
            wait()
            self.assertIn("plan only",model.call_args.args[1])
            self.assertEqual(bridge.jobs.recent(),[])
            self.post("/effort",effort="medium")
            self.assertEqual(len(wait()),4)
            self.post("/send",message="$reset")
            self.post("/send",message="After")
            rows=wait()
            self.assertNotIn("dashboard",model.call_args.args[1])
            self.assertEqual(rows[4]["body"],"Chat reset - Context cleared")
            self.post("/config",choice="neon")
            self.assertEqual(wait()[-1]["kind"],"divider")
            self.post("/send",message="Fresh")
            wait()
            self.assertNotIn("After",model.call_args.args[1])
            self.assertEqual(wait()[0]["body"],"Can you possibly give context of their discussions")
            bridge.chat.init()
            self.assertEqual(len(wait()),10)

    def test_project_journals_and_delivery(self):
        jobs=bridge.jobs
        with patch.object(jobs,"GITHUB_ROOT",Path(self.tmp.name)):
            root=Path(self.tmp.name)/"Example"
            root.mkdir()
            project=str(root.resolve())
            self.post("/config",project=project,choice="sonnet",effort="low")
            self.assertEqual(self.post("/chat",project=project)["effort"],"low")
            self.assertEqual(self.post("/chat")["effort"],"high")
            self.handoff("$dispatch codex verify",[self.plan(self.assignment(provider="codex",model=""))],project=project)
            job=jobs.recent()[0]["id"]
            self.assertEqual(jobs.recent(job)[0]["cwd"],project)
            self.assertFalse(self.post("/chat")["messages"])
            jobs.mark(job,"passed",result="**Complete**",review="PASS")
            with patch.object(bridge,"handle",return_value=dict(busy=False,output="")) as handle:
                self.assertTrue(jobs.deliver())
                for call in handle.call_args_list:
                    self.assertEqual(call.kwargs["payload"]["project"],project)
            reports=self.post("/reports",project=project)["reports"]
            self.assertEqual(len(reports),1)
            self.assertIn("**Complete**",self.post("/report",project=project,report=reports[0]["id"])["markdown"])
            self.assertFalse(self.post("/reports")["reports"])

    def test_markdown_enumeration(self):
        with patch.object(bridge.jobs,"GITHUB_ROOT",Path(self.tmp.name)):
            root=Path(self.tmp.name)/"Demo"
            (root/"reports").mkdir(parents=True)
            (root/"reports"/"demo.md").write_text("# Result")
            project=str(root.resolve())
            report=self.post("/reports",project=project)["reports"][0]
            self.assertEqual(self.post("/report",project=project,report=report["id"])["markdown"],"# Result")
            with self.assertRaises(HTTPError):
                self.post("/report",project=project,report="file:../other.md")

    def test_markdown_images(self):
        from PIL import Image
        with patch.object(bridge.jobs,"GITHUB_ROOT",Path(self.tmp.name)), \
             patch.object(bridge.jobs,"parse_allowed_workspaces",return_value=[]):
            root=Path(self.tmp.name)/"Demo"
            (root/"reports"/"shots").mkdir(parents=True)
            Image.new("RGB",(3000,1500),"red").save(root/"reports"/"shots"/"a.png")
            (root/"reports"/"demo.md").write_text("![shot](shots/a.png)")
            (root/"secret.txt").write_text("no")
            project=str(root.resolve())
            def image(ref,**extra):
                return self.post("/image",project=project,message=ref,**extra)["image"]
            from PIL import Image as I
            data=bridge.base64.b64decode(image("shots/a.png",report="file:reports/demo.md"))
            with I.open(bridge.io.BytesIO(data)) as shot:
                self.assertEqual(shot.size,(1440,720))
            self.assertTrue(image("reports/shots/a.png"))
            self.assertTrue(image((root/"reports"/"shots"/"a.png").as_uri()))
            self.assertTrue(image(str(root/"reports"/"shots"/"a.png")))
            outside=Path(tempfile.mkdtemp())
            self.addCleanup(lambda: __import__("shutil").rmtree(outside,ignore_errors=True))
            Image.new("RGB",(10,10)).save(outside/"b.png")
            for bad in ("secret.txt",str(outside/"b.png"),"../../b.png","missing.png"):
                with self.assertRaises(HTTPError) as error:
                    image(bad)
                self.assertEqual(error.exception.code,400)

    def test_usage_sources(self):
        import consumption
        with patch.object(bridge,"call",return_value=json.dumps(dict(accounts=[
            dict(id="sub",limitsSeenAt="then",fiveHour=dict(percent=0)),
            dict(id="main",limitsSeenAt="now",sevenDay=dict(percent=39))]))):
            readings=consumption.anthropic()
            self.assertEqual(readings["AnthropicX"]["week"],39)
            self.assertEqual(readings["AnthropicY"]["short"],0)
            self.assertIsNone(readings["AnthropicY"]["week"])
        with patch.object(consumption.subprocess,"check_output",return_value=
                          "Gemini Models Five Hour Limit Remaining 80%\nGemini Models Weekly Limit Remaining 66%"), \
                patch.object(bridge.chat,"weekly",None), patch.object(bridge.chat,"checked",0):
            self.assertEqual(consumption.google()["Google"],dict(week=34,short=20))

    def test_image_scope(self):
        import time
        from PIL import Image
        buf=bridge.io.BytesIO()
        Image.new("RGB",(32,32),"blue").save(buf,"PNG")
        with patch.object(bridge.chat,"complete",return_value="Blue") as model:
            self.post("/send",image=bridge.base64.b64encode(buf.getvalue()).decode())
            for _ in range(100):
                state=self.post("/chat")
                if not state["busy"]:break
                time.sleep(.01)
            self.assertTrue(model.call_args.args[2])
            msg=state["messages"][0]
            self.assertTrue(self.post("/picture",message=str(msg["id"]))["image"])
            with self.assertRaises(HTTPError):
                self.post("/picture",role="Evaluator",message=str(msg["id"]))

class ProviderTests(unittest.TestCase):
    def setUp(self):
        import tempfile
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = bridge.Path(self.temp.name)
        auth = patch.object(bridge.jobs,"authorization",return_value="test-turn")
        self.addCleanup(auth.stop)
        self.auth=auth.start()
        override = patch.object(bridge.jobs,"DB",self.root/"test.db")
        override.start()
        self.addCleanup(override.stop)

    def test_queue(self):
        jobs = bridge.jobs
        job = jobs.submit("gemini","Plan only")
        with patch.object(jobs,"run",return_value="Plan") as worker, patch.object(jobs,"evaluate",return_value=("CHANGES","Change this")) as evaluate:
            self.assertTrue(jobs.process())
            self.assertFalse(jobs.process())
            worker.assert_called_once()
            evaluate.assert_called_once_with(job,"Plan only","Plan")
            self.assertEqual(jobs.recent(job)[0]["state"],"changes requested")

    def test_review_does_not_execute(self):
        jobs = bridge.jobs
        job = jobs.submit("review","Check a change")
        with patch.object(jobs,"run") as worker, patch.object(jobs,"evaluate",return_value=("PASS","Good")):
            jobs.process()
            worker.assert_not_called()
            self.assertEqual(jobs.recent(job)[0]["state"],"passed")

    def test_preview(self):
        from PIL import Image
        name = "abcd1234abcd1234-200.png"
        folder = self.root / "Tandem/images"
        folder.mkdir(parents=True)
        Image.new("RGB",(2000,1000),"blue").save(folder/name)
        output = "    ember-gallery "+json.dumps({"images":[{"file":name,"caption":"Test"}]})
        with patch.object(bridge,"data",self.root):
            encoded = bridge.preview(name,output)["image"]
            with Image.open(bridge.io.BytesIO(bridge.base64.b64decode(encoded))) as image:
                self.assertEqual(image.size,(1440,720))
            self.assertRaises(ValueError,bridge.preview,name,"")
            self.assertRaises(ValueError,bridge.preview,"../"+name,output)
            self.assertEqual(list(bridge.pictures(f"> [Pasted picture saved at {folder/name}]")),[(name,"")])

    def test_wakeup_retry_and_reconciliation(self):
        jobs=bridge.jobs
        job=jobs.submit("review","Review one")
        jobs.mark(job,"reviewing")
        self.assertFalse(jobs.deliver())
        jobs.mark(job,"unverified",review="No evidence")
        with patch.object(bridge,"handle",return_value=dict(busy=True,output="")):
            self.assertFalse(jobs.deliver())
        with patch.object(bridge,"handle",side_effect=[dict(busy=False,output=""),TimeoutError()]):
            self.assertFalse(jobs.deliver())
        with jobs.connect() as db:
            self.assertEqual(db.execute("SELECT attempts FROM deliveries").fetchone()[0],1)
            db.execute("UPDATE deliveries SET retry_at=0")
        with patch.object(bridge,"handle",return_value=dict(busy=False,output=f"> [Workstation receipt #{job}] Job")) as call:
            self.assertTrue(jobs.deliver())
            call.assert_called_once_with("/chat")
        self.assertFalse(jobs.deliver())

    def test_failed_job_wakes_once(self):
        jobs=bridge.jobs
        job=jobs.submit("codex","Test")
        jobs.mark(job,"failed",error="provider unavailable")
        with patch.object(bridge,"handle",return_value=dict(busy=False,output="")) as call:
            self.assertTrue(jobs.deliver())
            self.assertEqual(call.call_args.args[0],"/send")
            self.assertIn("provider unavailable",call.call_args.args[1])
            self.assertFalse(jobs.deliver())
        jobs.mark(job,"failed")
        self.assertFalse(jobs.deliver())

    @patch.object(bridge.subprocess,"check_output")
    def test_usb_recovery(self,adb):
        adb.side_effect=["device","UsbFfs tcp:8000 tcp:8000","8766"]
        bridge.restore_usb("paired")
        self.assertEqual(adb.call_args.args[0],["adb","-s","paired","reverse","--no-rebind","tcp:8766","tcp:8766"])
        adb.reset_mock()
        adb.side_effect=["device","UsbFfs tcp:8766 tcp:8766"]
        bridge.restore_usb("paired")
        self.assertEqual(adb.call_count,2)

    def test_conversation_gate(self):
        from datetime import datetime,timezone
        jobs=bridge.jobs
        def user(text):
            return dict(type="user",sessionId="live",uuid="u",timestamp=datetime.now(timezone.utc).isoformat(),
                        message=dict(content=[dict(type="text",text=text)]))
        for question in ("Can you possibly give context of their discussions",
                         "I never said launch/dispatch/send off", "Do some research",
                         "Why did you send off an agent?", "Launch an agent?",
                         "Dispatch failed yesterday", "Please summarize job 5", "Fix this",
                         "[Workstation receipt #8] Dispatch an agent"):
            with self.assertRaises(jobs.ChatOnly):
                jobs.permission_from_turn([user(question)],"live")
        for phrase in ("Launch an agent to inspect the project","Dispatch: inspect the app",
                       "/dispatch check the renderer","Send off a worker to review","Dispatch Codex to investigate"):
            self.assertEqual(jobs.permission_from_turn([user(phrase)],"live"),"live:u")
        ended=dict(type="assistant",sessionId="live",message=dict(stop_reason="end_turn"))
        with self.assertRaises(jobs.ChatOnly):
            jobs.permission_from_turn([user("/dispatch review"),ended],"live")
        with self.assertRaises(jobs.ChatOnly):
            jobs.permission_from_turn([user("/dispatch review"),user("Just asking")],"live")

    def test_denial_and_single_use(self):
        jobs=bridge.jobs
        self.auth.side_effect=OSError()
        with self.assertRaises(jobs.ChatOnly):
            jobs.submit("codex","No authorization")
        self.assertEqual(jobs.recent(),[])
        self.auth.side_effect=None
        jobs.submit("codex","Authorized")
        with self.assertRaises(jobs.ChatOnly):
            jobs.submit("gemini","Second attempt")
        self.assertEqual(len(jobs.recent()),1)


class JobsAndCommandsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        auth = patch.object(bridge.jobs, "authorization", return_value=("test-turn", {}))
        self.addCleanup(auth.stop)
        self.auth = auth.start()
        override = patch.object(bridge.jobs, "DB", self.root / "test.db")
        override.start()
        self.addCleanup(override.stop)

    def test_command_parser_and_gate(self):
        jobs = bridge.jobs

        def user(text):
            return dict(
                type="user", sessionId="live", uuid="u1",
                timestamp=datetime.now(timezone.utc).isoformat(),
                message=dict(content=[dict(type="text", text=text)]),
            )

        # Natural-language $dispatch parses provider, model, effort, context, auto-compaction
        nat = "$dispatch Opus High Effort with 400k context auto-compaction. The task is to implement the LAN multiplayer support, and evaluate if we can test via VM."
        turn, cfg = jobs.permission_from_turn([user(nat)], "live", return_config=True)
        self.assertEqual(turn, "live:u1")
        self.assertEqual(cfg["provider"], "claude")
        self.assertEqual(cfg["model"], "opus")
        self.assertEqual(cfg["effort"], "high")
        self.assertEqual(cfg["context"], "400k")
        self.assertTrue(cfg["auto_compact"])

        nat2 = "$dispatch Codex gpt-6.3-astra medium 500k context in Make Alive workspace-write: fix functional bugs"
        _, cfg2 = jobs.permission_from_turn([user(nat2)], "live", return_config=True)
        self.assertEqual(cfg2["provider"], "codex")
        self.assertEqual(cfg2["model"], "gpt-6.3-astra")
        self.assertEqual(cfg2["effort"], "medium")
        self.assertEqual(cfg2["context"], "500k")
        self.assertEqual(cfg2["cwd"], "Make Alive")
        self.assertEqual(cfg2["sandbox"], "workspace-write")

        # $dispatch with bracketed combo config still passes and extracts config
        msg = '$dispatch [provider=codex model=gpt-6.3-astra effort=medium context=500k cwd="Make Alive" sandbox=workspace-write] Fix bugs'
        turn, cfg = jobs.permission_from_turn([user(msg)], "live", return_config=True)
        self.assertEqual(turn, "live:u1")
        self.assertEqual(cfg["provider"], "codex")
        self.assertEqual(cfg["model"], "gpt-6.3-astra")
        self.assertEqual(cfg["effort"], "medium")
        self.assertEqual(cfg["context"], "500k")
        self.assertEqual(cfg["cwd"], "Make Alive")
        self.assertEqual(cfg["sandbox"], "workspace-write")

        # $plan and $reset block job submission
        with self.assertRaises(jobs.ChatOnly):
            jobs.permission_from_turn([user("$plan design a settings screen")], "live")
        with self.assertRaises(jobs.ChatOnly):
            jobs.permission_from_turn([user("$reset")], "live")
        with self.assertRaises(jobs.ChatOnly):
            jobs.permission_from_turn([user("$dispatch")], "live")

        # Ordinary questions / negations / receipts stay blocked
        for q in (
            "Can you possibly give context of their discussions",
            "Why did you send off an agent?",
            "Don't launch an agent yet",
            "[Workstation receipt #8] Dispatch an agent",
            "Launch an agent?",
        ):
            with self.assertRaises(jobs.ChatOnly):
                jobs.permission_from_turn([user(q)], "live")

        # Legacy explicit phrases still work
        self.assertEqual(jobs.permission_from_turn([user("Dispatch: inspect the app")], "live"), "live:u1")
        self.assertEqual(jobs.permission_from_turn([user("/dispatch check renderer")], "live"), "live:u1")

    def test_submit_applies_header_combo_and_context_parse(self):
        jobs = bridge.jobs
        self.auth.return_value = ("t-combo", {
            "provider": "codex", "model": "gpt-6.2-sol",
            "effort": "high", "context": "500k", "sandbox": "workspace-write",
        })
        jid = jobs.submit(brief="Refactor module")
        row = jobs.recent(jid)[0]
        self.assertEqual(row["provider"], "codex")
        self.assertEqual(row["model"], "gpt-6.2-sol")
        self.assertEqual(row["effort"], "high")
        self.assertEqual(row["context_window"], "500k")
        self.assertEqual(row["sandbox"], "workspace-write")
        self.assertEqual(jobs.parse_context_window("1m"), 1_000_000)
        self.assertEqual(jobs.parse_context_window("272k"), 272_000)
        self.assertIsNone(jobs.parse_context_window("default"))

    def test_cancel_and_delete(self):
        jobs = bridge.jobs
        jid = jobs.submit(provider="codex", brief="Queued task")
        with self.assertRaises(ValueError):
            jobs.delete(jid)
        res = jobs.cancel(jid)
        self.assertEqual(res["state"], "cancelled")
        self.assertEqual(jobs.recent(jid)[0]["state"], "cancelled")
        dres = jobs.delete(jid)
        self.assertTrue(dres["ok"])
        self.assertEqual(jobs.recent(jid), [])

    def test_queue_and_no_review(self):
        jobs = bridge.jobs
        j1 = jobs.submit(provider="gemini", brief="Plan only")
        with patch.object(jobs, "run", return_value="Plan") as worker, \
             patch.object(jobs, "evaluate", return_value=("CHANGES", "Fix X")) as evaluate:
            self.assertTrue(jobs.process())
            worker.assert_called_once()
            evaluate.assert_called_once_with(j1, "Plan only", "Plan")
            self.assertEqual(jobs.recent(j1)[0]["state"], "changes requested")

        self.auth.return_value = ("t-2", {})
        j2 = jobs.submit(provider="codex", brief="Quick check", no_review=True)
        with patch.object(jobs, "run", return_value="OK"), \
             patch.object(jobs, "evaluate") as evaluate:
            self.assertTrue(jobs.process())
            evaluate.assert_not_called()
            self.assertEqual(jobs.recent(j2)[0]["state"], "passed")

    def test_tracked_thread_wakeup(self):
        jobs = bridge.jobs
        jobs.track_thread(129, "Astra layout", initial_busy=1, initial_state="working")
        with patch.object(bridge, "call") as call:
            call.side_effect = [
                json.dumps({"busy": False, "state": "done", "title": "Astra layout", "cwd":str(jobs.GITHUB_ROOT/"Shell")}),
                json.dumps({"lastMessage": "Layout finished cleanly."}),
            ]
            self.assertTrue(jobs.watch_threads())
        with patch.object(bridge, "handle") as handle:
            handle.side_effect = [dict(busy=False, output=""), {"ok": True}]
            self.assertTrue(jobs.deliver())
            self.assertEqual(handle.call_args_list[1].kwargs["payload"]["project"],str(jobs.GITHUB_ROOT/"Shell"))
            sent = handle.call_args_list[1].args
            self.assertEqual(sent[0], "/send")
            self.assertIn("thread #129", sent[1])
            self.assertIn("Layout finished cleanly", sent[1])
        self.assertFalse(jobs.deliver())

    def test_denial_and_single_use(self):
        jobs = bridge.jobs
        self.auth.side_effect = OSError()
        with self.assertRaises(jobs.ChatOnly):
            jobs.submit(provider="codex", brief="No auth")
        self.assertEqual(jobs.recent(), [])
        self.auth.side_effect = None
        jobs.submit(provider="codex", brief="Authorized")
        with self.assertRaises(jobs.ChatOnly):
            jobs.submit(provider="gemini", brief="Second attempt")
        self.assertEqual(len(jobs.recent()), 1)

    @patch.object(bridge.subprocess, "check_output")
    def test_usb_recovery(self, adb):
        adb.side_effect = ["device", "UsbFfs tcp:8000 tcp:8000", "8766"]
        bridge.restore_usb("paired")
        self.assertEqual(
            adb.call_args.args[0],
            ["adb", "-s", "paired", "reverse", "--no-rebind", "tcp:8766", "tcp:8766"],
        )


if __name__ == "__main__":
    unittest.main()
