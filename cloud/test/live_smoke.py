"""Exercise an authorized deployment with isolated NEXORA_QA_ profiles."""
import argparse
from base64 import b64decode, b64encode
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import secrets
import sys
from threading import Lock
import uuid
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen


def expect(condition, label):
    if not condition:
        raise RuntimeError(label)
    print(f"PASS {label}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("endpoint")
    parser.add_argument("--report", type=Path, help="New JSONL file for identifiers and outcomes")
    parser.add_argument("--photos-only", action="store_true", help="Check Drive and goal privacy only")
    args = parser.parse_args()
    endpoint = args.endpoint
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

    report_lock = Lock()
    if args.report:
        args.report.touch(exist_ok=False)

    def audit(event):
        if args.report:
            with report_lock, args.report.open("a", encoding="utf-8") as report:
                report.write(json.dumps(event, ensure_ascii=False) + "\n")

    def request(action=None, **fields):
        body = None
        if action is not None:
            body = json.dumps({"version": 1, "action": action, **fields}).encode()
        tracked = action in ("register", "push", "rotate_key", "privacy_set", "image_put")
        identity = {"action": action, "nickname": fields.get("nickname"), "server": fields.get("server")}
        if "batch" in fields:
            identity["batch"] = fields["batch"]
            identity["entities"] = [{key: change[key] for key in ("entity", "id", "deleted")}
                                    for change in fields["changes"]]
        if action == "image_put":
            identity["media_id"] = fields["id"]
        if tracked:
            audit({**identity, "phase": "attempt"})
        req = Request(endpoint, body, {"Content-Type": "application/json"})
        try:
            with urlopen(req, timeout=60) as response:
                if response.headers.get_content_type() != "application/json":
                    raise RuntimeError("Deployment returned non-JSON; check anonymous Web App access")
                result = json.load(response)
                if tracked:
                    audit({**identity, "phase": "result",
                           **{key: result[key] for key in ("ok", "error", "owner", "revision") if key in result}})
                return result
        except HTTPError as error:
            raise RuntimeError(f"Deployment returned HTTP {error.code}") from None
        except (URLError, TimeoutError):
            raise RuntimeError("Request to deployment failed or timed out") from None

    health = request()
    expect(health.get("ok") is True and health.get("version") == 1, "anonymous health")
    expect(health.get("hidden_qa_profiles") is True, "deploy QA visibility protection before writing")
    suffix = secrets.token_hex(5)
    server = f"NEXORA_QA_{suffix}"
    a = {"nickname": f"NEXORA_QA_A_{suffix}", "server": server, "secret": secrets.token_hex(32)}
    b = {"nickname": f"NEXORA_QA_B_{suffix}", "server": server, "secret": secrets.token_hex(32)}
    user_a = request("register", **a)
    user_b = request("register", **b)
    expect(user_a.get("ok") and user_b.get("ok") and user_a["owner"] != user_b["owner"],
           "register two independent test users")

    def entity(entity_name, **data):
        return {"entity": entity_name, "id": str(uuid.uuid4()), "base": 0, "deleted": False,
                "data": {"server": server, "date": 1, **data}}

    def push(credentials, *changes):
        return request("push", **credentials, batch=str(uuid.uuid4()), changes=changes)

    if args.photos_only:
        check_photos(request, push, entity, a, b)
        return

    duplicate = request("register", **{**b, "nickname": a["nickname"].lower()})
    expect(duplicate.get("error") == "nickname_unavailable", "case-insensitive nickname uniqueness")
    race = {"nickname": f"NEXORA_QA_R_{suffix}", "server": server}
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

    maximum = "9223372036854775807"
    for player, extra in [(a, "9007199254740993"), (b, "9007199254740994")]:
        account = entity("accounts", available=True)
        expect(push(player, account,
                    entity("transactions", kind=1, amount=maximum, credit=account["id"]),
                    entity("transactions", kind=1, amount=extra, credit=account["id"])).get("ok"),
               "write exact balances above Number.MAX_SAFE_INTEGER")

    product = str(uuid.uuid4())
    audit({"product_id": product, "nickname": a["nickname"], "owner": user_a["owner"]})

    def stock(kind, date, amount, **details):
        return entity("transactions", kind=kind, date=date, amount=amount,
                      category="Товарная партия" if kind == 4 else "Продажа из партии",
                      comment=json.dumps({"product": product, **details}))

    expect(push(a, stock(4, 1, maximum, units="3")).get("ok"), "accept maximum i64 lot value")
    expect(push(a, stock(4, 2, "1", units="1")).get("error") == "invalid_stock",
           "reject overflowing inventory cost")
    terms = {"units": "2", "price": "4500000000000000001",
             "commission_bps": 333, "cost": "6148914691236517204"}
    proceeds = "8700300000000000002"
    expect(push(a, stock(5, 2, str(int(proceeds) + 1), **terms)).get("error") == "invalid_stock",
           "reject a net sale amount off by one")
    expect(push(a, stock(5, 2, proceeds, **terms)).get("ok"), "accept the exact FIFO cost and commission")
    first_sale = stock(5, 3, "4500000000000000001", units="1", price="4500000000000000001",
                       commission_bps=0, cost="3074457345618258603")
    second_sale = {**first_sale, "id": str(uuid.uuid4())}
    with ThreadPoolExecutor(max_workers=2) as clients:
        attempts = [clients.submit(push, a, sale) for sale in (first_sale, second_sale)]
        sales = [attempt.result() for attempt in attempts]
    expect(sum(sale.get("ok") is True for sale in sales) == 1, "exactly one concurrent FIFO sale wins")
    for candidate, result in zip((first_sale, second_sale), sales):
        if result.get("ok"):
            continue
        if result.get("error") == "busy":
            result = push(a, candidate)
        expect(result.get("error") == "invalid_stock", "reject competing sale after stock is spent")

    visible_metrics = {"capital": True, "trade": True, "achievements": True}
    try:
        for player in (a, b):
            expect(request("privacy_set", **player, options=visible_metrics).get("ok"),
                   "opt in isolated ranking fixture")
        for metric in visible_metrics:
            ranks = request("rankings", **a, metric=metric, period="all")
            expect(ranks.get("ok") and not ranks["players"], f"hide QA profiles from {metric} rankings")
    finally:
        for player in (a, b):
            expect(request("privacy_set", **player, options={}).get("ok"), "remove QA metrics from rankings")

    next_key = secrets.token_hex(32)
    rotated = request("rotate_key", **a, next_secret=next_key)
    expect(rotated.get("owner") == user_a["owner"], "rotate key without changing the owner")
    expect(request("authenticate", **a).get("error") == "unauthorized", "reject revoked key")
    a["secret"] = next_key
    expect(request("authenticate", **a).get("owner") == user_a["owner"], "accept replacement key")
    check_photos(request, push, entity, a, b)


def check_photos(request, push, entity, a, b):
    media = str(uuid.uuid4())
    jpeg = (
        "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4n"
        "ICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIyMjIy"
        "MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAACAAIDASIAAhEBAxEB/8QAFQABAQAAAAAA"
        "AAAAAAAAAAAAAAX/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFQEBAQAAAAAAAAAAAAAAAAAAAwb/xAAUEQEA"
        "AAAAAAAAAAAAAAAAAAAA/9oADAMBAAIRAxEAPwCuAqSP/9k="
    )
    upload = request("image_put", **a, id=media, data=jpeg)
    expect(upload.get("ok"), "upload a private JPEG" + (": " + upload["error"] if "error" in upload else ""))
    expect(request("image_put", **a, id=media, data=jpeg).get("ok"), "retry the same image upload")
    expect(request("image_get", **a, id=media).get("data") == jpeg, "download exact photo bytes")
    expect(request("image_get", **b, id=media).get("error") == "missing_image", "isolate image by owner")
    directory = request("players", **b)
    expect(directory.get("ok") and not directory["players"], "hide QA profiles from the directory")
    goal = entity("goals", name="NEXORA QA goal", price="900", is_public=False,
                  public_photo=True, public_media=media)
    photo = {**entity("images", entity="goal", media_id=media), "id": goal["id"]}
    goal_batch = push(a, goal, photo)
    expect(goal_batch.get("ok"), "sync a goal and its photo link")
    pulled = request("pull", **a, after=goal_batch["revision"] - 1)
    expect(any(row["id"] == goal["id"] and row["entity"] == "goals" and row["data"]["price"] == "900"
               for batch in pulled["batches"] for row in batch["changes"]), "pull goal on second client")
    expect(request("public_goal_image", **b, player=a["nickname"], goal=goal["id"]).get("error") == "missing_image",
           "private goals never expose their photos")
    public = {**goal, "base": goal_batch["revision"], "data": {**goal["data"], "is_public": True}}
    published = push(a, public)
    expect(published.get("ok"), "save explicit photo consent on an isolated QA goal")
    try:
        expect(request("public_goal_image", **b, player=a["nickname"], goal=goal["id"]).get("error") == "missing_image",
               "hide QA photos even with explicit public consent")
    finally:
        expect(push(a, {**goal, "base": published["revision"]}).get("ok"), "hide the QA goal again")
    next_id = str(uuid.uuid4())
    raw = b64decode(jpeg)
    replacement = b64encode(raw[:2] + b"\xff\xfe\x00\x04QA" + raw[2:]).decode()
    expect(request("image_put", **a, id=media, data=replacement).get("error") == "image_id_reused",
           "reject different content under an existing photo ID")
    expect(request("image_put", **a, id=next_id, data=replacement).get("ok"), "upload replacement")
    changed = push(a, {**photo, "base": goal_batch["revision"],
                       "data": {**photo["data"], "media_id": next_id}})
    expect(changed.get("ok") and request("image_get", **a, id=next_id).get("data") == replacement,
           "download the replacement photo by its exact ID")
    deleted = push(a, {**photo, "base": changed["revision"], "deleted": True})
    expect(deleted.get("ok"), "append a photo deletion without changing journal revisions")

if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        sys.exit(str(error))
