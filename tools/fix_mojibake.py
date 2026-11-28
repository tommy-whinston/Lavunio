import os, re, io

targets = ['Lavunio-API/src', 'Lavunio-API/migrations', 'Lavunio/src-tauri/src']
fixed = 0
files_changed = 0
for root in targets:
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if d not in ('target', '.git')]
        for fn in files:
            if not fn.endswith(('.rs', '.sql')):
                continue
            p = os.path.join(dirpath, fn)
            text = io.open(p, encoding='utf-8', newline='').read()
            nl = '\r\n' if '\r\n' in text else '\n'
            lines = text.split(nl)
            changed = 0
            out = []
            for i, line in enumerate(lines):
                try:
                    rec = line.encode('cp1251').decode('utf-8')
                    if rec != line and re.search(r'[\u0400-\u04FF]', rec):
                        print(p.replace(os.sep, '/') + ':' + str(i + 1))
                        out.append(rec)
                        changed += 1
                        continue
                except Exception:
                    pass
                out.append(line)
            if changed:
                io.open(p, 'w', encoding='utf-8', newline='').write(nl.join(out))
                fixed += changed
                files_changed += 1
print('TOTAL fixed:', fixed, 'in', files_changed, 'files')
