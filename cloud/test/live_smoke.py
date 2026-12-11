"""Exercise a dedicated test deployment with generated profiles and test changes."""
from concurrent.futures import ThreadPoolExecutor
import json
import secrets
import sys
import uuid
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen


def expect(condition, label):
    if not condition:
        raise RuntimeError(label)
    print(f"PASS {label}", flush=True)


def main():
    if len(sys.argv) != 2:
        raise RuntimeError("Provide the test Apps Script /exec URL")
    endpoint = sys.argv[1]
    url = urlsplit(endpoint)
    if (
        url.scheme != "https"
        or url.netloc != "script.google.com"
        or not url.path.startswith("/macros/s/")
        or not url.path.endswith("/exec")
        or url.query
        or url.fragment
    ):
        raise RuntimeError("Expected an HTTPS script.google.com /exec URL")

    def request(action=None, **fields):
        body = None
        if action is not None:
            body = json.dumps({"version": 1, "action": action, **fields}).encode()
        req = Request(endpoint, body, {"Content-Type": "application/json"})
        try:
            with urlopen(req, timeout=60) as response:
                if response.headers.get_content_type() != "application/json":
                    raise RuntimeError("Deployment returned non-JSON; check anonymous Web App access")
                return json.load(response)
        except HTTPError as error:
            raise RuntimeError(f"Deployment returned HTTP {error.code}") from None
        except (URLError, TimeoutError):
            raise RuntimeError("Request to deployment failed or timed out") from None

    health = request()
    expect(health == {"ok": True, "version": 1}, "anonymous health")
    suffix = secrets.token_hex(5)
    a = {"nickname": f"QA_A_{suffix}", "server": "QA", "secret": secrets.token_hex(32)}
    b = {"nickname": f"QA_B_{suffix}", "server": "QA", "secret": secrets.token_hex(32)}
    user_a = request("register", **a)
    user_b = request("register", **b)
    expect(user_a.get("ok") and user_b.get("ok") and user_a["owner"] != user_b["owner"],
           "register two independent test users")
    duplicate = request("register", **{**b, "nickname": a["nickname"].lower()})
    expect(duplicate.get("error") == "nickname_unavailable", "case-insensitive nickname uniqueness")
    race = {"nickname": f"QA_Race_{suffix}", "server": "QA"}
    with ThreadPoolExecutor(max_workers=2) as clients:
        attempts = [clients.submit(request, "register", **race, secret=secrets.token_hex(32))
                    for _ in range(2)]
        results = [attempt.result() for attempt in attempts]
    expect(sum(item.get("ok") is True for item in results) == 1
           and sum(item.get("error") in ("nickname_unavailable", "busy") for item in results) == 1,
           "concurrent registration permits only one winner")
    for credentials, original in [(a, user_a), (b, user_b)]:
        auth = request("authenticate", **credentials)
        expect(auth.get("ok") and auth["owner"] == original["owner"], "authorize registered user")
    denied = request("authenticate", **{**a, "secret": b["secret"]})
    expect(denied.get("error") == "unauthorized", "reject incorrect key")
    baseline = request("pull", **a, after=0)
    while baseline.get("more"):
        baseline = request("pull", **a, after=baseline["cursor"])
    expect(baseline.get("ok"), "read initial cursor")
    change = {"entity": "transactions", "id": str(uuid.uuid4()), "base": 0,
              "deleted": False, "data": {"amount": "500", "kind": "income", "test": True}}
    packet = {"batch": str(uuid.uuid4()), "changes": [change]}
    first = request("push", **a, **packet)
    expect(first.get("ok"), "push test income")
    expect(request("push", **a, **packet) == first, "retry returns the original revision")
    reread = request("pull", **a, after=baseline["cursor"])
    expect(reread.get("ok"), "pull published changes")
    entries = [item for batch in reread["batches"] for item in batch["changes"]
               if item["id"] == change["id"]]
    expect(len(entries) == 1 and sum(int(row["data"]["amount"]) for row in entries) == 500,
           "server log contains one income; projection credits exactly 500")
    cross_read = request("pull", **b, owner=user_a["owner"], after=baseline["cursor"])
    expect(cross_read.get("ok") and not cross_read["batches"], "owner spoof cannot read private changes")
    cross_write = request("push", **b, owner=user_a["owner"], batch=str(uuid.uuid4()),
                          changes=[{**change, "base": first["revision"]}])
    expect(cross_write.get("error") == "conflict", "owner spoof cannot update private transaction")
    conflict = request("push", **a, batch=str(uuid.uuid4()), changes=[change])
    expect(conflict.get("error") == "conflict", "stale financial change conflicts")

    next_key = secrets.token_hex(32)
    rotated = request("rotate_key", **a, next_secret=next_key)
    expect(rotated.get("owner") == user_a["owner"], "rotate key without changing the owner")
    expect(request("authenticate", **a).get("error") == "unauthorized", "reject revoked key")
    a["secret"] = next_key
    expect(request("authenticate", **a).get("owner") == user_a["owner"], "accept replacement key")


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        sys.exit(str(error))
