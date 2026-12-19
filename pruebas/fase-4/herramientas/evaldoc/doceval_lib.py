import re, unicodedata
def norm(s): s = unicodedata.normalize('NFD', str(s)); s = ''.join(c for c in s if not unicodedata.category(c).startswith('M')); return re.sub(r'\s+', ' ', s.lower()).strip()
def lev(a, b):
    m, n = len(a), len(b)
    if not m: return n
    if not n: return m
    prev = list(range(n + 1))
    for i in range(1, m + 1):
        cur = [i] + [0] * n
        for j in range(1, n + 1): cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (0 if a[i - 1] == b[j - 1] else 1))
        prev = cur
    return prev[n]
TIPO = {'tarjeta': 'tarjeta', 'carta': 'carta', 'cv': 'curriculum', 'curriculum': 'curriculum', 'factura': 'factura', 'certificado': 'certificado', 'formulario': 'formulario', 'contrato': 'contrato'}
PAPEL = {'person_name': ['person_name', 'signature'], 'job_title': ['job_title'], 'organization': ['organization', 'customer'], 'email': ['email'], 'phone': ['phone'], 'url': ['url'], 'address': ['address'], 'date': ['date', 'due_date', 'year_range'],
  'amount': ['amount', 'amount_subtotal', 'amount_tax', 'amount_total'], 'heading': ['heading'], 'parrafo': ['paragraph'], 'salutation': ['salutation'], 'closing': ['closing'], 'subject': ['subject'], 'doc_number': ['doc_number'], 'tax_id': ['tax_id'], 'iban': ['iban'], 'quantity': ['quantity', 'value'], 'label': ['label', 'label_value']}
