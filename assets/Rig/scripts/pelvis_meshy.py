"""Meshy API client for the v7 pelvis jobs, run inside headless Blender (the key never leaves this process):

    blender -b --python pelvis_meshy.py -- probe                      # which add-on holds a key (prints yes/no only)
    blender -b --python pelvis_meshy.py -- balance
    blender -b --python pelvis_meshy.py -- start JOB.json OUT.json    # POST a task, write {endpoint, id, response}
    blender -b --python pelvis_meshy.py -- poll ENDPOINT ID OUT.json [TIMEOUT_S]
    blender -b --python pelvis_meshy.py -- download TASK.json DIR     # result files of OUR task only

The API key is read from the Blender MCP add-on preferences (never printed, logged or written). Images given to a
job as local paths are sent as base64 data URIs. Only the URLs a task response of ours returns are downloaded.

Round 4 (2026-12-11): API v2 (GA 2026-12-02; v1 stops 2027-03-15). A job JSON may say "api": "v2" (default v1 for
the old jobs): create = POST /openapi/v2/<type> (202 + the task object), read = GET /openapi/v2/tasks/<id>, results
in `output` (model_urls, texture_urls), balance /openapi/v2/balance, model data URIs as data:model/gltf-binary.
The live Blender can run it through runpy (`run(args)`), the poll then takes a short TIMEOUT and is called again.
"""

import base64
import json
import os
import sys
import time
import urllib.error
import urllib.request

import bpy

API = 'https://api.meshy.ai'
V2 = '/openapi/v2/'
ENDPOINTS = {
    'text-to-3d': '/openapi/v2/text-to-3d',
    'image-to-3d': '/openapi/v1/image-to-3d',
    'multi-image-to-3d': '/openapi/v1/multi-image-to-3d',
    'retexture': '/openapi/v1/retexture',
    'remesh': '/openapi/v1/remesh',
    'text-to-texture': '/openapi/v1/text-to-texture',
}


def find_key():
    """(addon module, attribute) of a non-empty Meshy-looking key in the add-on preferences, and the key."""
    for name, addon in bpy.context.preferences.addons.items():
        prefs = getattr(addon, 'preferences', None)
        if prefs is None:
            continue
        for prop in prefs.bl_rna.properties:
            ident = prop.identifier
            if prop.type != 'STRING':
                continue
            low = ident.lower()
            if 'meshy' in low or ('key' in low and 'meshy' in name.lower()):
                value = getattr(prefs, ident, '')
                if value:
                    return (name, ident), value
    return None, None


def headers(key):
    return {'Authorization': f'Bearer {key}', 'Content-Type': 'application/json', 'User-Agent': 'rig-tools/1.0'}


def request(method, path, key, body=None, timeout=120):
    data = json.dumps(body).encode('utf-8') if body is not None else None
    req = urllib.request.Request(API + path, data=data, method=method, headers=headers(key))
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, json.loads(resp.read().decode('utf-8') or 'null')
    except urllib.error.HTTPError as err:
        text = err.read().decode('utf-8', 'replace')
        try:
            return err.code, json.loads(text)
        except ValueError:
            return err.code, {'raw': text[:2000]}


def data_uri(path):
    ext = os.path.splitext(path)[1].lower()
    mime = {'.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.glb': 'application/octet-stream',
            '.gltf': 'application/octet-stream', '.obj': 'application/octet-stream', '.fbx': 'application/octet-stream'}[ext]
    if V2_MODE and ext in ('.glb', '.gltf'):
        mime = 'model/gltf-binary'
    with open(path, 'rb') as f:
        return f'data:{mime};base64,' + base64.b64encode(f.read()).decode('ascii')


def resolve_files(body):
    """Replaces values 'file:<path>' (also inside lists) with data URIs."""
    out = {}
    for k, v in body.items():
        if isinstance(v, str) and v.startswith('file:'):
            out[k] = data_uri(v[5:])
        elif isinstance(v, list):
            out[k] = [data_uri(x[5:]) if isinstance(x, str) and x.startswith('file:') else x for x in v]
        else:
            out[k] = v
    return out


V2_MODE = False


def balance(key):
    return request('GET', '/openapi/v2/balance' if V2_MODE else '/openapi/v1/balance', key)


def task_path(endpoint, task_id):
    return V2 + 'tasks/' + task_id if V2_MODE else ENDPOINTS[endpoint] + '/' + task_id


def main():
    run(sys.argv[sys.argv.index('--') + 1:])


def run(args):
    global V2_MODE
    if args and args[0] == '--v2':
        V2_MODE = True
        args = args[1:]
    where, key = find_key()
    if args[0] == 'probe':
        print('MESHY_KEY_PRESENT', bool(key), where[0] if where else None)
        return
    if not key:
        print('MESHY_ERROR no key in add-on preferences')
        return
    if args[0] == 'balance':
        print('MESHY_BALANCE', json.dumps(balance(key)))
    elif args[0] == 'start':
        job = json.load(open(args[1]))
        V2_MODE = job.get('api') == 'v2'
        status, before = balance(key)
        body = resolve_files(job['body'])
        path = V2 + job['endpoint'] if V2_MODE else ENDPOINTS[job['endpoint']]
        code, resp = request('POST', path, key, body, timeout=600)
        task_id = (resp.get('id') if V2_MODE else resp.get('result')) if isinstance(resp, dict) else None
        rec = {'endpoint': job['endpoint'], 'http': code, 'task_id': task_id, 'response': resp,
               'balance_before': before, 'started_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}
        json.dump(rec, open(args[2], 'w'), indent=1)
        print('MESHY_START', code, task_id, json.dumps(resp)[:500])
    elif args[0] == 'poll':
        endpoint, task_id, out = args[1], args[2], args[3]
        timeout = float(args[4]) if len(args) > 4 else 1800
        t0 = time.time()
        last = None
        while True:
            code, resp = request('GET', task_path(endpoint, task_id), key)
            st = resp.get('status') if isinstance(resp, dict) else None
            prog = resp.get('progress') if isinstance(resp, dict) else None
            if (st, prog) != last:
                print('MESHY_POLL', time.strftime('%H:%M:%S'), code, st, prog, flush=True)
                last = (st, prog)
            if st in ('SUCCEEDED', 'FAILED', 'CANCELED', 'EXPIRED') or code >= 400 or time.time() - t0 > timeout:
                break
            time.sleep(15)
        _, after = balance(key)
        resp = resp if isinstance(resp, dict) else {'raw': resp}
        resp['_balance_after'] = after
        resp['_poll_seconds'] = round(time.time() - t0)
        json.dump(resp, open(out, 'w'), indent=1)
        print('MESHY_DONE', st, json.dumps(after))
    elif args[0] == 'download':
        task = json.load(open(args[1]))
        if isinstance(task.get('output'), dict):  # v2: results under output
            task = dict(task, **task['output'])
        os.makedirs(args[2], exist_ok=True)
        urls = {}
        for k, v in (task.get('model_urls') or {}).items():
            if v:
                urls[f'model.{k}'] = v
        for i, tex in enumerate(task.get('texture_urls') or []):
            for k, v in tex.items():
                if v:
                    urls[f'tex{i}_{k}.png'] = v
        if task.get('thumbnail_url'):
            urls['thumbnail.png'] = task['thumbnail_url']
        for name, url in urls.items():
            if not url.startswith('https://'):
                continue
            dest = os.path.join(args[2], name)
            with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'rig-tools/1.0'}),
                                        timeout=600) as resp, open(dest, 'wb') as f:
                f.write(resp.read())
            print('MESHY_FILE', name, os.path.getsize(dest))


if __name__ == '__main__':
    main()
