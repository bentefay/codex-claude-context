"""Exercise the installed plugin without a live account, marketplace or model."""
import http.server
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
CODEX = os.environ.get("CODEX_REAL_BIN") or shutil.which("codex")
NAME = "codex-claude-context"


class Responses(http.server.BaseHTTPRequestHandler):
    requests = []

    def do_POST(self):
        raw = self.rfile.read(int(self.headers["Content-Length"]))
        self.requests.append(json.loads(raw))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        message = dict(type="message", id="msg_1", role="assistant", status="completed",
                       content=[dict(type="output_text", text="ok")])
        if len(self.requests)==1:
            message = dict(type="function_call", id="fc1", call_id="c1", name="exec_command",
                           arguments=json.dumps(dict(cmd="cat sample.txt")))
        for event in [dict(type="response.created", response=dict(id="r1")),
                      dict(type="response.output_item.done", output_index=0, item=message),
                      dict(type="response.completed", response=dict(id="r1", status="completed", output=[message]))]:
            self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())


def smoke(root):
    home, profile, repo = root / "home", root / "orca-home", root / "repo"
    for directory in home, profile, repo:
        directory.mkdir()
    env = dict(HOME=str(home), CODEX_HOME=str(profile), PATH=f"{ROOT}/target/debug:{os.environ['PATH']}",
               XDG_CACHE_HOME=str(root / "cache"), LANG="C.UTF-8")
    def codex(*args, **kwargs):
        result = subprocess.run([CODEX, *args], env=env, cwd=repo, timeout=35,
                                capture_output=True, text=True, **kwargs)
        if result.returncode:
            raise RuntimeError(result.stderr[-2500:])
        return result.stdout

    source = root / "market"
    for directory in [".agents/plugins", "plugin"]:
        shutil.copytree(ROOT / directory, source / directory)
    (repo / ".git").mkdir()
    commands = repo / ".claude/commands"
    commands.mkdir(parents=True)
    (commands / "demo.md").write_text("---\ndescription: CatalogWitness\n---\nBodyWitness $ARGUMENTS")
    (repo / "sample.txt").write_text("sample")
    (repo / ".claude/rules").mkdir()
    (repo / ".claude/rules/sample.md").write_text("---\npaths: sample.txt\n---\nRuleWitness")
    print(codex("plugin", "marketplace", "add", str(source)))
    installed = json.loads(codex("plugin", "add", NAME + "@claude-context", "--json"))
    assert Path(installed["installedPath"]).is_relative_to(profile)
    trust = "--dangerously-bypass-hook-trust"  # disposable home and synthetic repo only
    with subprocess.Popen([CODEX, trust, "app-server", "--stdio"], cwd=repo, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as server:
        timer = threading.Timer(30, server.kill)
        timer.start()
        try:
            def rpc(number, method, params):
                print(json.dumps(dict(id=number, method=method, params=params)), file=server.stdin, flush=True)
                for line in server.stdout:
                    response = json.loads(line)
                    if response.get("id") == number:
                        assert "result" in response, response
                        return response["result"]
                raise RuntimeError("app-server closed")
            rpc(1, "initialize", dict(clientInfo=dict(name="context-smoke", version="1")))
            print('{"method":"initialized","params":{}}', file=server.stdin, flush=True)
            hooks = rpc(2, "hooks/list", {})["data"][0]["hooks"]
            events = {hook["eventName"].lower() for hook in hooks if hook["enabled"]}
            assert {"sessionstart", "pretooluse", "userpromptsubmit", "sessionend", "postcompact"} <= events, events
            skills = rpc(3, "skills/list", dict(cwds=[str(repo)], forceReload=True))["data"][0]["skills"]
            names = {skill["name"] for skill in skills if skill["enabled"]}
            assert {NAME + ":reload", NAME + ":load"} <= names, names
            print("Registered hooks and native skills", events, names)
        finally:
            timer.cancel()
            server.terminate()

    with http.server.HTTPServer(("127.0.0.1", 0), Responses) as mock:
        threading.Thread(target=mock.serve_forever, daemon=True).start()
        (profile / "config.toml").open("a").write(f"""
[model_providers.fixture]
name = "fixture"
base_url = "http://127.0.0.1:{mock.server_port}/v1"
wire_api = "responses"
request_max_retries = 0
stream_max_retries = 0
""")
        try:
            for prompt in ("Hello", "claude:demo argument"):
                codex(trust, "exec", "--skip-git-repo-check", "--ephemeral", "-c", 'model_provider="fixture"',
                      "-m", "gpt-5", prompt)
                request = json.dumps(Responses.requests[-1]["input"])
                assert "CatalogWitness" in request, request[-1500:]
                assert ("BodyWitness" in request) == prompt.startswith("claude:")
                if prompt=="Hello":
                    assert "RuleWitness" not in json.dumps(Responses.requests[0]["input"])
                    assert "RuleWitness" in request, request[-1200:]
                else:
                    assert "BodyWitness argument" in request
        finally:
            mock.shutdown()
    assert not (profile / "skills/demo").exists()
    print("Real Codex session sent the catalog and loaded the requested body only on demand")


with tempfile.TemporaryDirectory(dir=ROOT / "target") as temporary:
    smoke(Path(temporary))
