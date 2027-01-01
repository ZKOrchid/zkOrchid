"""Local zkOrchid CLI bindings. Supply the executable path if it is outside PATH."""
import json
import subprocess

class Client:
    def __init__(self, executable="zkorchid"):
        self.executable = executable

    def _call(self, action, request):
        proc = subprocess.run([self.executable, action], input=json.dumps(request),
                              text=True, capture_output=True, check=False)
        if proc.returncode and not proc.stdout:
            raise ValueError(proc.stderr.strip() or "zkOrchid execution failed")
        return json.loads(proc.stdout)

    def check(self, source):
        return self._call("check", {"source": source})

    def run(self, source, **inputs):
        return self._call("run", {"source": source, "inputs": inputs})["result"]

    def prove(self, source, **inputs):
        return self._call("prove", {"source": source, "inputs": inputs})

    def verify(self, bundle, expected_source):
        return (bundle["source"] == expected_source.strip()
                and self._call("verify", bundle)["valid"])

    def verify_policy(self, bundle, expected_source, policy):
        return self._call("verify-policy", {
            "bundle": bundle, "source": expected_source, "policy": policy
        })["accepted"] is True

    def invoice_mainnet(self, source, recipient):
        return self._call("invoice-mainnet", {"source": source, "recipient": recipient})["uri"]

    def invoice(self, source, recipient):
        return self._call("invoice", {"source": source, "recipient": recipient})["uri"]


# Preserve the original SDK import for existing clients.
ZKOrchid = Client
