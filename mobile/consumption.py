"""Read-only usage sources. Keep slow providers off the bridge request path."""
import json
import os
import re
import subprocess
import threading
import time
from datetime import datetime, timezone
from http.client import HTTPSConnection

import jobs
import conversation


def anthropic():
    import bridge
    result = {}
    accounts = json.loads(bridge.call("account_usage"))["accounts"]
    for account in accounts:
        key = {"main":"AnthropicX", "sub":"AnthropicY"}.get(account["id"])
        if key and account.get("limitsSeenAt"):
            result[key] = dict(seen=account["limitsSeenAt"],
                               short=(account.get("fiveHour") or {}).get("percent"),
                               week=(account.get("sevenDay") or {}).get("percent"))
    return result


def openai():
    with subprocess.Popen([jobs._find_codex_cli(), "app-server", "--listen", "stdio://"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          text=True, encoding="utf8", creationflags=conversation.CREATE) as proc:
        timeout = threading.Timer(16, proc.kill)
        timeout.start()
        try:
            def send(method, params, seq=None):
                obj = dict(method=method, params=params)
                if seq is not None:
                    obj["id"] = seq
                print(json.dumps(obj), file=proc.stdin, flush=True)

            send("initialize", {"clientInfo":{"name":"workstation","version":"1"}}, 1)
            for line in proc.stdout:
                reply = json.loads(line)
                if reply.get("id") == 1:
                    send("initialized", {})
                    send("account/rateLimits/read", {}, 2)
                elif reply.get("id") == 2:
                    result = reply["result"]
                    limits = (result.get("rateLimitsByLimitId") or {}).get("codex") or result["rateLimits"]
                    windows = {}
                    for item in (limits.get("primary"), limits.get("secondary")):
                        if item and item.get("windowDurationMins") in (300,10080):
                            windows["short" if item["windowDurationMins"]==300 else "week"] = item["usedPercent"]
                    return {"OpenAI":windows}
            raise RuntimeError("No rate limits")
        finally:
            timeout.cancel()
            proc.terminate()


def google():
    output = subprocess.check_output(["agy","usage"],timeout=18,encoding="utf8",
        errors="replace",stderr=subprocess.DEVNULL,creationflags=conversation.CREATE)
    weekly = conversation.parse_weekly(output)
    short = re.search(r"^Gemini Models\s+Five Hour Limit Remaining\s+([\d.]+)%",output,re.M|re.I)
    if weekly is not None:
        conversation.weekly, conversation.checked = weekly,time.monotonic()
    return {"Google":dict(week=None if weekly is None else round(100-weekly,1),
                          short=round(100-float(short[1]),1) if short else None)}


def deepseek():
    conn = HTTPSConnection("api.deepseek.com",timeout=10)
    try:
        conn.request("GET","/user/balance",headers={"Authorization":"Bearer "+os.environ["DEEPSEEK_API_KEY"]})
        response = conn.getresponse()
        if response.status != 200:
            raise ValueError("Balance unavailable")
        items = json.load(response)["balance_infos"]
        return {"DeepSeek":{"balance":" · ".join(f"{x['currency']} {x['total_balance']}" for x in items)}}
    finally:
        conn.close()


_sources = [(anthropic,("AnthropicX","AnthropicY"),8), (openai,("OpenAI",),45),
            (google,("Google",),45), (deepseek,("DeepSeek",),45)]
_lock = threading.Lock()
_cache = {}
_due = {}


def update(source, keys, seconds):
    try:
        readings = source()
    except Exception:
        readings = {}
    with _lock:
        for key in keys:
            value = readings.get(key,{})
            if value.get("balance") or any(value.get(k) is not None for k in ("short","week")):
                value.setdefault("seen",datetime.now(timezone.utc).isoformat())
                _cache[key] = value
            else:
                _cache[key] = dict(_cache.get(key,{}), stale=True)
        _due[source] = time.monotonic()+(seconds if readings else min(10,seconds))


def snapshot():
    with _lock:
        for source, keys, seconds in _sources:
            if time.monotonic() >= _due.get(source,0):
                _due[source] = float("inf")
                threading.Thread(target=update,args=(source,keys,seconds),daemon=True).start()
        return {"accounts":dict(_cache)}
