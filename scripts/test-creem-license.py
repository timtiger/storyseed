import urllib.request, json

base = "https://test-api.creem.io/v1"
api_key = __import__("os").environ["CREEM_TEST_API_KEY"]
license_key = __import__("os").environ["CREEM_TEST_LICENSE_KEY"]

# Step 1: Activate
print("=== Step 1: Activate ===")
data = json.dumps({"key": license_key, "instance_name": "test-machine"}).encode()
req = urllib.request.Request(base + "/licenses/activate", data=data, method="POST")
req.add_header("x-api-key", api_key)
req.add_header("Content-Type", "application/json")

try:
    resp = urllib.request.urlopen(req)
    result = json.loads(resp.read())
    print(json.dumps(result, indent=2))

    instance = result.get("instance")
    if isinstance(instance, list) and instance:
        instance_id = instance[-1].get("id")
    elif isinstance(instance, dict):
        instance_id = instance.get("id")
    else:
        instance_id = None
    print("Instance ID:", instance_id)

    if instance_id:
        print()
        print("=== Step 2: Validate ===")
        data2 = json.dumps({"key": license_key, "instance_id": instance_id}).encode()
        req2 = urllib.request.Request(base + "/licenses/validate", data=data2, method="POST")
        req2.add_header("x-api-key", api_key)
        req2.add_header("Content-Type", "application/json")
        resp2 = urllib.request.urlopen(req2)
        result2 = json.loads(resp2.read())
        print(json.dumps(result2, indent=2))
        status = result2.get("status")
        print("Status:", status)
        if status == "active":
            print("SUCCESS: License is active, OmniDraw Pro verified!")
        else:
            print("WARN: License status is not active:", status)
except urllib.error.HTTPError as e:
    print("HTTP Error:", e.code, e.reason)
    print(e.read().decode())
except Exception as e:
    print("Error:", e)
