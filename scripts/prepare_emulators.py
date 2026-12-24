# Name the interpreter use of this file - Purpose: Prepare the local emulators that the cloud tests expect
"""Creates one bucket or container on each local storage emulator. Run before the cloud tests."""
# Import signing and encoding tools - Purpose: The Azure emulator needs a signed request
import base64, hashlib, hmac
# Import time formatting and web requests - Purpose: Date the request and send it
import email.utils, urllib.error, urllib.request

# Name the bucket used by the tests - Purpose: Unique to this tool
NAME = "distributed-training-config-checker-test"
# Name the publicly documented Azurite development key - Purpose: It is a fixed test value and not a secret
KEY = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw=="
# Write the small job used by the read test - Purpose: Nine is not eight, so the check finds a mismatch
JOB = b'{"machine":{"node_count":2,"processes_per_node":4},"world_size":9}'


# Define a function called send - Purpose: Send one local request and report the status
def send(method, url, headers=None, body=b""):
    # Build the request - Purpose: Local emulators only
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    # Try the request - Purpose: An existing bucket answers with an error that is fine
    try:
        # Return the status code - Purpose: Show what happened
        return urllib.request.urlopen(request, timeout=10).status
    # Handle a refusal - Purpose: Report the code instead of stopping
    except urllib.error.HTTPError as error:
        # Return the status code - Purpose: A conflict means it already exists
        return error.code


# Create the Amazon bucket - Purpose: The moto emulator accepts an unsigned request
print("amazon", send("PUT", f"http://127.0.0.1:5001/{NAME}"))
# Create the Google bucket - Purpose: The fake server takes a JSON body
print("google", send("POST", "http://127.0.0.1:4443/storage/v1/b", {"content-type": "application/json"}, f'{{"name":"{NAME}"}}'.encode()))
# Store the job on the Google emulator - Purpose: This emulator refuses the upload of the client library
print("google object", send("POST", f"http://127.0.0.1:4443/upload/storage/v1/b/{NAME}/o?uploadType=media&name=inputs%2Fjob.json", {"content-type": "application/octet-stream"}, JOB))
# Format the current time - Purpose: The signature covers the date
date = email.utils.formatdate(usegmt=True)
# Build the text to sign - Purpose: Follow the Azure shared key layout
text = "PUT\n" + "\n" * 11 + f"x-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{NAME}\nrestype:container"
# Sign the text - Purpose: Prove knowledge of the test key
signature = base64.b64encode(hmac.new(base64.b64decode(KEY), text.encode(), hashlib.sha256).digest()).decode()
# Create the Azure container - Purpose: The client library cannot create one
print("azure", send("PUT", f"http://127.0.0.1:10000/devstoreaccount1/{NAME}?restype=container", {"x-ms-date": date, "x-ms-version": "2021-08-06", "Content-Type": "", "Authorization": f"SharedKey devstoreaccount1:{signature}"}))
