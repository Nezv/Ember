"""Run against a disposable journal before installing (requires bridge port free)."""
import base64
import json
import subprocess
import tempfile
import threading
import time
from pathlib import Path
from unittest.mock import patch
from urllib.request import Request, build_opener, ProxyHandler
import bridge
import conversation
import jobs


def verify(folder):
    jobs.DB=folder/"test.db"
    conversation.init()
    conversation.weekly,conversation.checked=61,time.monotonic()
    server=bridge.ThreadingHTTPServer(("127.0.0.1",8766),bridge.Handler)
    secret=json.loads((bridge.remote/"config.json").read_text())["token"]
    server.auth=("Bearer "+secret).encode()
    threading.Thread(target=server.serve_forever,daemon=True).start()
    import zipfile
    with zipfile.ZipFile("builds/Workstation/Ember.zip") as package:
        exe=package.extract("core/ember-core.exe",folder)
    proc=subprocess.Popen([exe],stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE,text=True,encoding="utf8")
    def send(data):
        proc.stdin.write(json.dumps(data)+"\n")
        proc.stdin.flush()
    def pc(path,**body):
        send(dict(type="call",cmd="workstation",id=1,args=dict(path=path,body=body)))
        reply=json.loads(proc.stdout.readline())
        assert not reply.get("err"),reply.get("err")
        return reply["ok"]
    def phone(path,**body):
        req=Request("http://127.0.0.1:8766"+path,json.dumps(body).encode(),{"Authorization":"Bearer "+secret})
        with build_opener(ProxyHandler({})).open(req,timeout=10) as resp:
            return json.load(resp)
    try:
        send(dict(type="hello",contract="1",app_name="Workstation",data_dir=str(folder),
                  package_dir=str(folder),old_names=["Shell"]))
        assert json.loads(proc.stdout.readline())["type"]=="ready"
        assert pc("/health")["ok"]
        assert pc("/chat")["model"]=="sonnet"
        phone("/config",choice="neon",effort="low")
        assert pc("/chat")["effort"]=="low"
        img=base64.b64encode(Path("../Shell/src-tauri/icons/128x128.png").read_bytes()).decode()
        with patch.object(conversation,"complete",return_value="Plan"):
            pc("/send",message="$plan icon",image=img)
            for _ in range(40):
                state=phone("/chat")
                if not state["busy"]: break
                time.sleep(.05)
            assert state["messages"][-1]["body"]=="Plan"
            assert phone("/picture",message=str(state["messages"][0]["id"]))["image"]
        phone("/send",message="$reset")
        assert pc("/chat")["messages"][-1]["body"]==conversation.DIVIDER
        plan=dict(tool="dispatch",reply="I scoped a lint review.",workers=[dict(
            project="active",target="new",provider="gemini",model="gemini-4-neon",
            title="Lint",effort="high",brief="Identify lint checks without editing files.")])
        with patch.object(conversation,"complete",return_value=json.dumps(plan)):
            pc("/send",message="$dispatch [provider=gemini effort=high] plan lint")
            for _ in range(40):
                if not phone("/chat")["busy"]: break
                time.sleep(.05)
        assert phone("/jobs")["jobs"][0]["provider"]=="gemini"
        project=str(Path("../Shell").resolve())
        pc("/config",project=project,effort="medium")
        assert phone("/chat",project=project)["effort"]=="medium"
        assert not phone("/chat",project=project)["messages"]
        phone("/send",project=project,message="$reset")
        assert pc("/chat",project=project)["messages"][-1]["kind"]=="divider"
        assert pc("/chat")["effort"]=="low"
        print("Compiled Ember core and phone HTTP round trip passed. No live dispatch.")
    finally:
        send(dict(type="stop"))
        proc.wait(timeout=10)
        server.shutdown()
        server.server_close()


if __name__=="__main__":
    with tempfile.TemporaryDirectory() as tmp:
        verify(Path(tmp))

