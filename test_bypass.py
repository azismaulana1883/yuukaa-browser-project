import urllib.request
import re
import urllib.parse
import http.cookiejar
url = 'https://drive.usercontent.google.com/download?id=1csZw9cNXmiyGfDudQduBxtr0KsRWHJzN&export=download&authuser=0'
cj = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(cj))
req = urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'})
try:
    with opener.open(req) as res:
        body = res.read().decode('utf-8')
        form_match = re.search(r'<form.*?id="download-form".*?>(.*?)</form>', body, re.DOTALL)
        if form_match:
            form_inner = form_match.group(1)
            inputs = re.findall(r'<input.*?name="(.*?)".*?value="(.*?)"', form_inner)
            params = {k: v for k, v in inputs if k}
            action_match = re.search(r'action="(.*?)"', body)
            if action_match:
                action = action_match.group(1)
                new_url = action + '?' + urllib.parse.urlencode(params)
                req2 = urllib.request.Request(new_url, headers={'User-Agent': 'Mozilla/5.0'})
                with opener.open(req2) as res2:
                    body2 = res2.read().decode('utf-8', errors='ignore')
                    print(body2[:500])
except Exception as e:
    print(e)
