import json
from pathlib import Path
tokens = json.loads(Path(__file__).with_name("tokens.json").read_text())
def luminance(color):
    rgb = [int(color[i:i+2], 16)/255 for i in (1,3,5)]
    return sum(w*(x/12.92 if x <= .04045 else ((x+.055)/1.055)**2.4)
               for x,w in zip(rgb,(.2126,.7152,.0722)))
for theme in ("light","dark"):
    values = tokens[theme]
    pairs = [(f,b) for f in ("text","secondary","error","focus","actionBorder") for b in ("canvas","surface")]
    for f,b in pairs + [("onAction","action"),("onAlert","alert"),("onWarning","warning"),("onAlternate","alternate")]:
        a,z = sorted(map(luminance,(values[f],values[b])))
        ratio = (z+.05)/(a+.05)
        print(theme,f,b,round(ratio,2))
        assert ratio >= (3 if f in ("focus","actionBorder") else 4.5)
