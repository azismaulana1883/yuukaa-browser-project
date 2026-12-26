import urllib.request
import re

url = 'https://drive.usercontent.google.com/download?id=1csZw9cNXmiyGfDudQduBxtr0KsRWHJzN&export=download&authuser=0'
req = urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'})
try:
    with urllib.request.urlopen(req) as res:
        body = res.read().decode('utf-8')
        links = re.findall(r'href=[\'\"]?([^\'\" >]+)', body)
        forms = re.findall(r'action=[\'\"]?([^\'\" >]+)', body)
        print('Links:', links)
        print('Forms:', forms)
        
        with open('gdrive_debug.html', 'w', encoding='utf-8') as f:
            f.write(body)
except Exception as e:
    print(e)
