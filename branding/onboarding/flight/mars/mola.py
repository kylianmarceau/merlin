"""Fetch a window of a MOLA MEGDR tile (big-endian int16 rows, no header) with
HTTP multi-range requests, so only the window crosses the network.

Usage: mola.py <tile url> <out> <row0> <row1> <col0> <col1> <tile samples>
"""
import http.client
import sys
import urllib.parse
from concurrent.futures import ThreadPoolExecutor

url, out = sys.argv[1], sys.argv[2]
row0, row1, col0, col1, samples = map(int, sys.argv[3:8])
parsed = urllib.parse.urlparse(url)
row_bytes = samples * 2
width = (col1 - col0) * 2


def get(ranges):
    conn = http.client.HTTPSConnection(parsed.netloc, timeout=120)
    conn.request('GET', parsed.path, headers={'Range': 'bytes=' + ','.join(f'{a}-{b}' for a, b in ranges)})
    response = conn.getresponse()
    body = response.read()
    ctype = response.getheader('Content-Type', '')
    conn.close()
    if len(ranges) == 1 and response.status == 206 and 'multipart' not in ctype:
        return [body]
    boundary = ctype.split('boundary=')[1].strip().encode()
    parts = []
    for chunk in body.split(b'--' + boundary)[1:]:
        if chunk.startswith(b'--'):
            break
        _, _, data = chunk.partition(b'\r\n\r\n')
        parts.append(data[:-2] if data.endswith(b'\r\n') else data)
    if len(parts) != len(ranges) or any(len(p) != width for p in parts):
        raise IOError('incomplete multi-range response')
    return parts


def fetch(batch):
    error = None
    for _ in range(5):
        try:
            return batch, get([(r * row_bytes + col0 * 2, r * row_bytes + col1 * 2 - 1) for r in batch])
        except Exception as e:  # retry transient failures
            error = e
    raise error


rows = list(range(row0, row1))
results = {}
with ThreadPoolExecutor(6) as pool:
    for batch, parts in pool.map(fetch, [rows[i:i + 64] for i in range(0, len(rows), 64)]):
        results.update(zip(batch, parts))
with open(out, 'wb') as f:
    for r in rows:
        f.write(results[r])
