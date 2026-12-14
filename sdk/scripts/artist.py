artist = (sideb.get('track') or {}).get('artist', '')
print(json.dumps({"message": "PYTHON   /   ARTIST", "search": "artist:" + artist}))
