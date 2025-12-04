#!/usr/bin/env python3
import requests
import os

# Test file upload endpoint
def test_file_upload():
    url = "http://localhost:8080/api/files/upload"
    
    # Create a test file
    test_file_path = "test_video.mp4"
    with open(test_file_path, "wb") as f:
        f.write(b"fake video content for testing" * 1000)  # Create a small test file
    
    try:
        with open(test_file_path, "rb") as f:
            files = {"file": (test_file_path, f, "video/mp4")}
            data = {
                "target_filename": "uploaded_video.mp4",
                "auto_rename": "true"
            }
            
            response = requests.post(url, files=files, data=data)
            print(f"Status Code: {response.status_code}")
            print(f"Response: {response.json()}")
            
    except Exception as e:
        print(f"Error: {e}")
    finally:
        # Clean up test file
        if os.path.exists(test_file_path):
            os.remove(test_file_path)

if __name__ == "__main__":
    test_file_upload()