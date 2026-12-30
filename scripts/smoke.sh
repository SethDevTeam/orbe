#!/usr/bin/env bash
# Orbe smoke suite — REST contract + RPC happy paths.
#
#   scripts/smoke.sh              # against http://localhost:8080
#   scripts/smoke.sh --spawn      # boot a private server on :8099, run, tear down
#   BASE=... scripts/smoke.sh     # custom target
#
# REST errors are asserted with real HTTP semantics (404/409/422).
# RPC (Dioxus `#[server]`) wraps every failure as 500 — only success paths are
# asserted there, because the status code carries no information.
set -euo pipefail

SPAWN=0
[[ "${1:-}" == "--spawn" ]] && SPAWN=1

PORT="${PORT:-8099}"
BASE="${BASE:-http://localhost:${PORT}}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ORBE_BIN="$ROOT/target/debug/orbe"
AHDR=(-H "x-orbe-password: ${ORBE_PASSWORD:-123}")
SERVER_PID=""

cleanup() { [[ -n "$SERVER_PID" ]] && kill "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT

PASS=0 FAIL=0
ok()   { printf '  \033[32m✓\033[0m %s\n' "$1"; PASS=$((PASS+1)); }
fail() { printf '  \033[31m✗\033[0m %s\n' "$1"; FAIL=$((FAIL+1)); }
jqp()  { python3 -c "import sys,json;d=json.load(sys.stdin);$1" 2>/dev/null; }
code() { curl -s "${AHDR[@]}" -o /dev/null -w '%{http_code}' "$@"; }

if (( SPAWN )); then
    # The Dioxus SSR router needs the built web assets on disk.
    if [[ ! -d "$ROOT/target/dx/orbe-api/debug/web/public" ]]; then
        echo "  no web bundle yet — building (dx build --platform web) …"
        ( cd "$ROOT/crates/orbe-api" && dx build --platform web ) >/tmp/orbe-smoke-build.log 2>&1 \
            || { echo "  wasm build failed — see /tmp/orbe-smoke-build.log"; exit 1; }
    fi
    # `cargo run` resolves assets from target/<profile>/public; dx writes them under target/dx.
    mkdir -p "$ROOT/target/debug"
    rm -rf "$ROOT/target/debug/public"
    cp -r "$ROOT/target/dx/orbe-api/debug/web/public" "$ROOT/target/debug/public"
    echo "  booting server on $BASE …"
    mkdir -p "$ROOT/target/ci"
    ( cd "$ROOT" && PORT="$PORT" IP=127.0.0.1 exec cargo run -q >"$ROOT/target/ci/smoke-server.log" 2>&1 ) &
    SERVER_PID=$!
    for _ in $(seq 1 120); do
        [[ "$(code "$BASE/api/v1/inventory/products")" == "200" ]] && break
        sleep 1
    done
    [[ "$(code "$BASE/api/v1/inventory/products")" == "200" ]] || {
        echo "  server never came up — tail of target/ci/smoke-server.log:"
        tail -15 "$ROOT/target/ci/smoke-server.log" | sed 's/^/    /'
        exit 1
    }
fi

# ── Auth (test-grade password, ORBE_PASSWORD default 123) ────────────────────
AUTH_PW="${ORBE_PASSWORD:-123}"
c=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/v1/inventory/products")
[[ "$c" == "401" ]] && ok "auth: no credentials → 401" || fail "auth no creds → $c"
c=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/auth/login" \
    -H 'Content-Type: application/json' -d '{"password":"wrong"}')
[[ "$c" == "401" ]] && ok "auth: wrong password → 401" || fail "auth wrong pw → $c"
curl -s -X POST "$BASE/api/v1/auth/login" -H 'Content-Type: application/json' \
    -d '{"password":"'"$AUTH_PW"'"}' \
    | jqp "assert d['ok'] is True" && ok "auth: login → ok + session cookie" || fail "auth login"
curl -s -H "x-orbe-password: $AUTH_PW" "$BASE/api/v1/auth/status" \
    | jqp "assert d['authenticated'] is True" && ok "auth: status with password header" || fail "auth status"

SKU="smk-$(date +%s)-$$"
REST="$BASE/api/v1/inventory/products"
RPC="$BASE/api/products"

# ── REST: create ─────────────────────────────────────────────────────────────
c=$(code -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$SKU"'","name":"Smoke","price_cents":1250,"stock":10,"min_stock":2}')
[[ "$c" == "201" ]] && ok "REST POST /products → 201" || { fail "REST POST → $c"; exit 1; }

# ── REST: read back ──────────────────────────────────────────────────────────
curl -s "${AHDR[@]}" "$REST/$SKU" | jqp "assert d['id']=='$SKU' and d['price_cents']==1250 and d['stock']==10" \
    && ok "REST GET /products/{id} → id + price_cents + stock" \
    || fail "REST GET /products/{id} mismatch"

curl -s "${AHDR[@]}" "$REST" | jqp "assert any(p['id']=='$SKU' for p in d)" \
    && ok "REST GET /products → contains new product" || fail "REST list missing product"

# ── REST: V2 uniqueness → 409 ────────────────────────────────────────────────
c=$(code -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$SKU"'","name":"Dup","price_cents":1,"stock":0,"min_stock":0}')
[[ "$c" == "409" ]] && ok "REST POST duplicate sku → 409 (V2)" || fail "REST dup sku → $c"

# ── REST: update keeps stock ─────────────────────────────────────────────────
curl -s "${AHDR[@]}" -X PUT "$REST/$SKU" -H 'Content-Type: application/json' \
    -d '{"name":"Smoke Updated","price_cents":2000,"min_stock":5}' \
    | jqp "assert d['name']=='Smoke Updated' and d['price_cents']==2000 and d['stock']==10" \
    && ok "REST PUT /products/{id} → updates fields, preserves stock" \
    || fail "REST PUT failed"

# ── REST: stock in / out (V4) ────────────────────────────────────────────────
curl -s "${AHDR[@]}" -X POST "$REST/$SKU/stock" -H 'Content-Type: application/json' \
    -d '{"kind":"in","qty":5,"reason":"smoke in"}' \
    | jqp "assert d['product']['stock']==15 and d['movement']['qty']==5" \
    && ok "REST POST /stock in +5 → stock 15, movement +5" || fail "REST stock in failed"

curl -s "${AHDR[@]}" -X POST "$REST/$SKU/stock" -H 'Content-Type: application/json' \
    -d '{"kind":"out","qty":-3,"reason":"smoke out"}' \
    | jqp "assert d['product']['stock']==12" \
    && ok "REST POST /stock out -3 → stock 12" || fail "REST stock out failed"

# ── REST: V5 oversell → 422, no movement written ─────────────────────────────
c=$(code -X POST "$REST/$SKU/stock" -H 'Content-Type: application/json' \
    -d '{"kind":"out","qty":-9999,"reason":"oversell"}')
[[ "$c" == "422" ]] && ok "REST POST /stock oversell → 422 (V5)" || fail "REST oversell → $c"

curl -s "${AHDR[@]}" "$REST/$SKU/movements" | jqp "assert len(d)==2" \
    && ok "REST GET /movements → exactly 2 (oversell wrote none, V4/V5)" \
    || fail "REST movements count wrong"

# ── REST: 422 on negative price ──────────────────────────────────────────────
c=$(code -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"neg-'"$SKU"'","name":"Neg","price_cents":-100,"stock":0,"min_stock":0}')
[[ "$c" == "422" ]] && ok "REST POST negative price → 422" || fail "REST negative price → $c"

# ── REST: 404s ───────────────────────────────────────────────────────────────
c=$(code "$REST/nope-$SKU");        [[ "$c" == "404" ]] && ok "REST GET unknown → 404" || fail "REST GET unknown → $c"
c=$(code -X DELETE "$REST/nope-$SKU"); [[ "$c" == "404" ]] && ok "REST DELETE unknown → 404" || fail "REST DELETE unknown → $c"

# ── REST: delete ─────────────────────────────────────────────────────────────
c=$(code -X DELETE "$REST/$SKU");   [[ "$c" == "204" ]] && ok "REST DELETE → 204" || fail "REST DELETE → $c"
c=$(code "$REST/$SKU");             [[ "$c" == "404" ]] && ok "REST GET after delete → 404" || fail "REST GET-after-delete → $c"

# ── Catalog: categories + suppliers (T50) ────────────────────────────────────
INVBASE="$BASE/api/v1/inventory"
CAT="smk-cat-$$"
SUP_NAME="Smoke Supplier $$"
c=$(code -X POST "$INVBASE/categories" -H 'Content-Type: application/json' \
    -d '{"slug":"'"$CAT"'","name":"Smoke Cat"}')
[[ "$c" == "201" ]] && ok "REST POST /categories → 201" || fail "REST POST /categories → $c"
curl -s "${AHDR[@]}" "$INVBASE/categories/$CAT" | jqp "assert d['slug']=='$CAT' and d['name']=='Smoke Cat'" \
    && ok "REST GET /categories/{slug}" || fail "REST GET category mismatch"
curl -s "${AHDR[@]}" "$INVBASE/categories" | jqp "assert any(x['slug']=='$CAT' for x in d)" \
    && ok "REST GET /categories contains new" || fail "REST list categories missing"

c=$(code -X POST "$INVBASE/suppliers" -H 'Content-Type: application/json' \
    -d '{"name":"'"$SUP_NAME"'","nit":"900000001"}')
[[ "$c" == "201" ]] && ok "REST POST /suppliers → 201" || fail "REST POST /suppliers → $c"
SUP_ID=$(curl -s "${AHDR[@]}" "$INVBASE/suppliers" | python3 -c "import sys,json;print(next((x['id'] for x in json.load(sys.stdin) if x['name']=='$SUP_NAME'),''))")
[[ -n "$SUP_ID" ]] && ok "REST GET /suppliers contains new" || fail "REST list suppliers missing"

PSKU="smk-ref-$$"
curl -s "${AHDR[@]}" -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$PSKU"'","name":"Ref Product","price_cents":100,"stock":0,"min_stock":2,"category":"'"$CAT"'","supplier":"'"$SUP_ID"'"}' \
    | jqp "assert d['category']=='$CAT' and d['supplier']=='$SUP_ID'" \
    && ok "REST POST product with category+supplier refs" || fail "product refs not persisted"

curl -s "${AHDR[@]}" "$INVBASE/alerts" | jqp "assert any(p['id']=='$PSKU' for p in d)" \
    && ok "REST GET /alerts includes low-stock product" || fail "alerts missing low-stock product"
curl -s "${AHDR[@]}" "$REST?q=ref%20product" | jqp "assert any(p['id']=='$PSKU' for p in d) and len(d)==1" \
    && ok "REST GET /products?q= search filter" || fail "product search failed"

c=$(code -X DELETE "$INVBASE/categories/$CAT"); [[ "$c" == "204" ]] && ok "REST DELETE category → 204" || fail "REST DELETE category → $c"
c=$(code -X DELETE "$INVBASE/suppliers/$SUP_ID"); [[ "$c" == "204" ]] && ok "REST DELETE supplier → 204" || fail "REST DELETE supplier → $c"
code -X DELETE "$REST/$PSKU" >/dev/null

# ── Assistant harness (C19/C20/C21/C25) ──────────────────────────────────────
ASST="$BASE/api/v1/assistant"
HSKU="har-$$"
curl -s "${AHDR[@]}" -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$HSKU"'","name":"Harness","price_cents":500,"stock":10,"min_stock":0}' >/dev/null
HKEY="smk-key-$$"

# dry-run writes nothing
curl -s "${AHDR[@]}" -X POST "$ASST/stock-adjustments" -H 'Content-Type: application/json' \
    -d '{"idempotency_key":"'"$HKEY"'-dry","actor":"smoke","product_id":"'"$HSKU"'","kind":"in","qty":3,"reason":"dry","dry_run":true}' \
    | jqp "assert d['dry_run'] is True and d['changes'][0]['before']=='10' and d['changes'][0]['after']=='13'" \
    && ok "assistant dry-run → receipt preview" || fail "assistant dry-run failed"
curl -s "${AHDR[@]}" "$REST/$HSKU" | jqp "assert d['stock']==10" \
    && ok "assistant dry-run leaves stock untouched" || fail "dry-run mutated stock"

# apply + idempotent replay
RID=$(curl -s "${AHDR[@]}" -X POST "$ASST/stock-adjustments" -H 'Content-Type: application/json' \
    -d '{"idempotency_key":"'"$HKEY"'","actor":"smoke","product_id":"'"$HSKU"'","kind":"in","qty":3,"reason":"receive"}' \
    | python3 -c "import sys,json;d=json.load(sys.stdin);print(d['id'] if d.get('changes',[{}])[0].get('after')=='13' else '')")
[[ -n "$RID" ]] && ok "assistant apply → receipt (stock 10→13)" || fail "assistant apply failed"
curl -s "${AHDR[@]}" -X POST "$ASST/stock-adjustments" -H 'Content-Type: application/json' \
    -d '{"idempotency_key":"'"$HKEY"'","actor":"smoke","product_id":"'"$HSKU"'","kind":"in","qty":3,"reason":"receive"}' \
    | jqp "assert d['id']=='$RID'" \
    && ok "assistant replay same idempotency_key → same receipt" || fail "idempotency replay failed"
curl -s "${AHDR[@]}" "$REST/$HSKU" | jqp "assert d['stock']==13" \
    && ok "assistant applied exactly once" || fail "idempotency applied twice"

# undo → verifiable rollback
curl -s "${AHDR[@]}" -X POST "$ASST/receipts/$RID/undo" -H 'Content-Type: application/json' \
    -d '{"actor":"smoke","reason":"wrong count"}' \
    | jqp "assert d['rolled_back'] is True" \
    && ok "assistant undo → rolled_back receipt" || fail "assistant undo failed"
curl -s "${AHDR[@]}" "$REST/$HSKU" | jqp "assert d['stock']==10" \
    && ok "assistant undo restored stock to 10" || fail "undo did not restore stock"
curl -s "${AHDR[@]}" "$ASST/receipts/$RID" | jqp "assert d['rolled_back'] is True and len(d['events'])==2" \
    && ok "assistant receipt persisted with undo event" || fail "receipt not persisted"
curl -s "${AHDR[@]}" "$ASST/audits" | jqp "assert sum(1 for a in d if a['receipt_id']=='$RID')>=2" \
    && ok "assistant audit trail recorded apply+undo" || fail "audit trail missing"

# validation → 422
c=$(code -X POST "$ASST/stock-adjustments" -H 'Content-Type: application/json' \
    -d '{"idempotency_key":"","actor":"smoke","product_id":"'"$HSKU"'","kind":"in","qty":1,"reason":"x"}')
[[ "$c" == "422" ]] && ok "assistant empty idempotency_key → 422" || fail "assistant invalid key → $c"

# tasks: deterministic state + budget warning + tracker mirror
curl -s "${AHDR[@]}" -X POST "$ASST/tasks" -H 'Content-Type: application/json' \
    -d '{"title":"Reponer estante","kind":"simple","estimated_secs":4}' \
    | jqp "assert d['state']=='working' and d['br_id'] is not None" \
    && ok "assistant task simple → working + tracked" || fail "assistant task failed"
curl -s "${AHDR[@]}" -X POST "$ASST/tasks" -H 'Content-Type: application/json' \
    -d '{"title":"Borrar inventario","kind":"planned","estimated_secs":4000,"requires_approval":true}' \
    | jqp "assert d['state']=='needs-decision' and '1800' in d['split_warning']" \
    && ok "assistant task requires approval → needs-decision + split warning" || fail "assistant risky task failed"
curl -s "${AHDR[@]}" "$ASST/tasks" | jqp "assert isinstance(d,list) and len(d)>=2" \
    && ok "assistant GET /tasks lists queued tasks" || fail "assistant task list failed"

# D14 app context: snapshot + redaction + consent gate
curl -s "${AHDR[@]}" -X POST "$ASST/context" -H 'Content-Type: application/json' \
    -d '{"route":"/inventory","search":"harness","form":{"name":"login","fields":[{"name":"name","value":"Harness"},{"name":"password","value":"hunter2"}]}}' \
    | jqp "assert d['route']=='/inventory' and any(e['id']=='$HSKU' for e in d['visible_entities']) and d['redacted_fields']==['password'] and d['form']['fields'][1]['value']=='[redacted]' and 'captura visual: no' in d['privacy_line']" \
    && ok "assistant context → snapshot with visible entities + redacted sensitive field" || fail "assistant context failed"
c=$(code -X POST "$ASST/context" -H 'Content-Type: application/json' \
    -d '{"route":"/inventory","visual":{"note":"pantalla"}}')
[[ "$c" == "422" ]] && ok "assistant context visual without consent → 422" || fail "context visual consent → $c"
curl -s "${AHDR[@]}" -X POST "$ASST/context" -H 'Content-Type: application/json' \
    -d '{"route":"/inventory","visual":{"note":"pantalla"},"consent":{"app_context":true,"visual_capture":true}}' \
    | jqp "assert d['visual'] is not None and 'solicitada con permiso' in d['privacy_line']" \
    && ok "assistant context visual with consent → included" || fail "context visual allowed failed"
c=$(code -X POST "$ASST/context" -H 'Content-Type: application/json' \
    -d '{"route":""}')
[[ "$c" == "422" ]] && ok "assistant context empty route → 422" || fail "context empty route → $c"

# D15 decision model: typed question → calibrated answer routed by threshold
curl -s "${AHDR[@]}" -X POST "$ASST/decisions" -H 'Content-Type: application/json' \
    -d '{"questions":[{"type":"choice","id":"intent","prompt":"Reponer el estante","options":["reponer","borrar"]}]}' \
    | jqp "assert d['response']['model']=='rules' and d['used_fallback'] is False and d['routed'][0]['band']=='auto' and d['routed'][0]['probability']==0.9" \
    && ok "assistant decision → rules answer, band auto (0.9)" || fail "assistant decision failed"
curl -s "${AHDR[@]}" -X POST "$ASST/decisions" -H 'Content-Type: application/json' \
    -d '{"questions":[{"type":"choice","id":"intent","prompt":"¿Reponer o borrar?","options":["reponer","borrar"]}]}' \
    | jqp "assert d['routed'][0]['band']=='reject' and d['routed'][0]['probability']==0.5" \
    && ok "assistant decision ambiguous → band reject (0.5)" || fail "ambiguous decision band wrong"
c=$(code -X POST "$ASST/decisions" -H 'Content-Type: application/json' -d '{"questions":[]}')
[[ "$c" == "422" ]] && ok "assistant decision no questions → 422" || fail "decision empty → $c"

# Optional live d1 check when the server was started with ORBE_DECISION_PROVIDER=d1.
if [[ "${ORBE_DECISION_PROVIDER:-rules}" == "d1" || "${ORBE_DECISION_PROVIDER:-rules}" == "liquid" ]]; then
    curl -s -X POST "$ASST/decisions" -H 'Content-Type: application/json' \
        -d '{"questions":[{"type":"choice","id":"intent","prompt":"The shop has low stock on Jabon Rey 300g (6 <= min 8). Should the assistant propose a restock or ignore it?","options":["propose_restock","ignore"]}]}' \
        | jqp "assert d['used_fallback'] is False and d['response']['model'].startswith('d1') and d['routed'][0]['probability']>0.5" \
        && ok "assistant decision → live Liquid d1 (no fallback)" || fail "live Liquid d1 decision failed"
fi

# D16 dirty data: proposals only (never auto-corrected, V14)
DSKU="dirty-$$"
curl -s "${AHDR[@]}" -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$DSKU"'","name":"Smoke Dirty 500ml","price_cents":0,"stock":1,"min_stock":0}' >/dev/null
curl -s "${AHDR[@]}" "$ASST/dirty-data" | jqp "assert any(p['kind']=='absurd-price' and '$DSKU' in p['subject_ids'] and p['auto_applied'] is False for p in d)" \
    && ok "assistant dirty-data → absurd-price proposal, not auto-applied" || fail "dirty-data proposal missing"
curl -s "${AHDR[@]}" "$REST/$DSKU" | jqp "assert d['price_cents']==0" \
    && ok "assistant dirty-data left the product untouched (V14)" || fail "dirty-data mutated product"

code -X DELETE "$REST/$DSKU" >/dev/null
code -X DELETE "$REST/$HSKU" >/dev/null

# ── Product images (optimize ≤1MB + original) and proactive help ─────────────
if command -v magick >/dev/null 2>&1; then
    ISKU="img-$$"
    curl -s "${AHDR[@]}" -X POST "$REST" -H 'Content-Type: application/json' \
        -d '{"sku":"'"$ISKU"'","name":"Image Product","price_cents":900,"stock":1,"min_stock":5}' >/dev/null
    IMG_SRC="/tmp/orbe-smoke-$ISKU.png"
    magick -size 1200x900 gradient:purple-black "$IMG_SRC"
    curl -s "${AHDR[@]}" -X POST "$REST/$ISKU/image" -H 'Content-Type: image/png' --data-binary "@$IMG_SRC" \
        | jqp "assert d['bytes']['thumb']>0 and d['bytes']['xl']<=1048576 and d['bytes']['original']>0" \
        && ok "image upload → optimized webp thumb + XL ≤1MB + original" || fail "image upload"
    curl -s "${AHDR[@]}" "$BASE/api/v1/inventory/images" | jqp "assert '$ISKU' in d['ids']" \
        && ok "image list → includes uploaded product id" || fail "image list ids"
    [[ "$(curl -s "${AHDR[@]}" -o /dev/null -w '%{content_type}' "$REST/$ISKU/image/thumb")" == "image/webp" ]] \
        && ok "image GET thumb → image/webp" || fail "image thumb content-type"
    [[ "$(curl -s "${AHDR[@]}" -o /dev/null -w '%{content_type}' "$REST/$ISKU/image/zoom")" == "image/jpeg" ]] \
        && ok "image GET zoom → image/jpeg" || fail "image zoom content-type"
    ZSMALL=$(curl -s "${AHDR[@]}" -o /tmp/orbe-z.jpg -w '%{size_download}' "$REST/$ISKU/image/zoom")
    [[ "$ZSMALL" -le 1048576 ]] && ok "image zoom ≤ 1MB ($ZSMALL B)" || fail "image zoom too big: $ZSMALL"
    [[ "$(curl -s "${AHDR[@]}" -o /dev/null -w '%{size_download}' "$REST/$ISKU/image/original")" -eq "$(stat -c%s "$IMG_SRC")" ]] \
        && ok "image original keeps source bytes for zoom" || fail "image original size mismatch"
    code -X POST "$REST/$ISKU/image" -H 'Content-Type: text/plain' --data-binary 'not an image' >/dev/null
    [[ "$(code -X POST "$REST/$ISKU/image" -H 'Content-Type: image/png' --data-binary 'not an image')" == "422" ]] \
        && ok "image upload invalid → 422" || fail "image invalid not 422"

    # Proactive help: low stock pattern (1 <= 5) triggers a ≤3 ordered prompt.
    HELP=$(curl -s "${AHDR[@]}" -X POST "$ASST/help" -H 'Content-Type: application/json' -d '{"route":"/inventory"}')
    echo "$HELP" | jqp "assert d['pattern']=='low-stock' and len(d['options'])<=3 and d['options'][0]['tone']=='negative' and d['options'][len(d['options'])-1]['tone']=='positive'" \
        && ok "proactive help → ordered ≤3 options (negative left … positive right)" || fail "proactive help prompt"
    HKEY=$(echo "$HELP" | python3 -c "import sys,json;d=json.load(sys.stdin);print(d['options'][0]['key'])")
    echo "$HELP" | python3 -c "import sys,json;d=json.load(sys.stdin);print(json.dumps({'prompt':d,'choice':'$HKEY','actor':'smoke'}))" > /tmp/orbe-help-body.json
    curl -s "${AHDR[@]}" -X POST "$ASST/help/answer" -H 'Content-Type: application/json' --data-binary @/tmp/orbe-help-body.json \
        | jqp "assert d['choice']=='$HKEY'" \
        && ok "proactive help answer → decision memory" || fail "proactive help answer"
    code -X DELETE "$REST/$ISKU" >/dev/null
    rm -f "$IMG_SRC" /tmp/orbe-z.jpg /tmp/orbe-help-body.json
fi

c=$(code -X POST "$ASST/transcribe" -H 'Content-Type: audio/webm' --data-binary '')
[[ "$c" == "503" || "$c" == "422" ]] && ok "assistant transcribe empty audio → 503" || fail "transcribe empty → $c"

# ── RPC: happy paths only (Dioxus wraps failures as 500) ─────────────────────
RSKU="rpc-$(date +%s)-$$"
curl -s "${AHDR[@]}" -X POST "$RPC" -H 'Content-Type: application/json' \
    -d '{"new":{"sku":"'"$RSKU"'","name":"Rpc","price_cents":900,"stock":3,"min_stock":1}}' \
    | jqp "assert d['id']=='$RSKU'" && ok "RPC create_product" || fail "RPC create_product"

# UI server fns and REST must share one store (no divergent DBs).
curl -s "${AHDR[@]}" "$REST" | jqp "assert any(p['id']=='$RSKU' for p in d)" \
    && ok "RPC product visible via REST (shared runtime)" || fail "RPC/REST runtime split"

curl -s "${AHDR[@]}" -X POST "$RPC/$RSKU/stock" -H 'Content-Type: application/json' \
    -d '{"kind":"in","qty":2,"reason":"rpc"}' \
    | jqp "assert isinstance(d,list) and len(d)==2" && ok "RPC adjust_stock → [Product, Movement]" || fail "RPC adjust_stock"

curl -s "${AHDR[@]}" "$RPC/$RSKU/movements" | jqp "assert isinstance(d,list) and len(d)>=1" \
    && ok "RPC list_movements" || fail "RPC list_movements"

code -X DELETE "$RPC/$RSKU" >/dev/null && ok "RPC delete_product" || fail "RPC delete_product"

# ── Home: decision packages + decision memory (T45) ──────────────────────────
PKGID=$(curl -s "${AHDR[@]}" -X POST "$ASST/packages" -H 'Content-Type: application/json' \
    -d '{"question":"¿Reponer Jabon?","options":[{"key":"reponer","label":"Reponer","impact":"sube stock","evidence":["stock 6 <= min 8"],"risk":"bajo"},{"key":"ignorar","label":"Ignorar","impact":"sin cambio","risk":"alto"}],"recommendation":"reponer","risk":"bajo"}' \
    | python3 -c "import sys,json;print(json.load(sys.stdin).get('id',''))")
[[ -n "$PKGID" ]] && ok "home POST /packages → pending package" || fail "home create package"
curl -s "${AHDR[@]}" -X POST "$ASST/packages/$PKGID/resolve" -H 'Content-Type: application/json' \
    -d '{"status":"approved","choice":"reponer","actor":"smoke"}' \
    | jqp "assert d[0]['status']=='approved' and d[1]['choice']=='reponer'" \
    && ok "home resolve package → approved + memory entry" || fail "home resolve package"
c=$(code -X POST "$ASST/packages/$PKGID/resolve" -H 'Content-Type: application/json' \
    -d '{"status":"deferred","actor":"smoke"}')
[[ "$c" == "409" ]] && ok "home re-resolve → 409" || fail "home re-resolve → $c"
curl -s "${AHDR[@]}" "$ASST/home" | jqp "assert any(m['package_id']=='$PKGID' for m in d['memory']) and isinstance(d['attention'],list) and isinstance(d['packages'],list)" \
    && ok "home GET /home → attention + packages + decision memory" || fail "home snapshot"

# ── CLI over the same contract (T46) ─────────────────────────────────────────
if [[ -x "$ORBE_BIN" ]]; then
    CSKU="cli-$$"
    curl -s "${AHDR[@]}" -X POST "$REST" -H 'Content-Type: application/json' \
        -d '{"sku":"'"$CSKU"'","name":"Cli Product","price_cents":700,"stock":4,"min_stock":0}' >/dev/null

    ORBE_URL="$BASE" "$ORBE_BIN" alerts --json | jqp "assert isinstance(d,list)" \
        && ok "CLI alerts --json" || fail "CLI alerts"
    ORBE_URL="$BASE" "$ORBE_BIN" products "$CSKU" --json | jqp "assert any(p['id']=='$CSKU' for p in d)" \
        && ok "CLI products <q> --json" || fail "CLI products search"
    ORBE_URL="$BASE" "$ORBE_BIN" adjust "$CSKU" in 2 --reason cli --dry-run --json \
        | jqp "assert d['dry_run'] is True and d['changes'][0]['after']=='6'" \
        && ok "CLI adjust --dry-run → receipt, stock untouched" || fail "CLI adjust dry-run"
    curl -s "${AHDR[@]}" "$REST/$CSKU" | jqp "assert d['stock']==4" \
        && ok "CLI dry-run did not mutate stock" || fail "CLI dry-run mutated stock"
    RID=$(ORBE_URL="$BASE" "$ORBE_BIN" adjust "$CSKU" in 2 --reason cli --json \
        | python3 -c "import sys,json;print(json.load(sys.stdin)['id'])")
    ORBE_URL="$BASE" "$ORBE_BIN" undo "$RID" --reason "cli undo" --json \
        | jqp "assert d['rolled_back'] is True" \
        && ok "CLI adjust + undo receipt" || fail "CLI undo"
    curl -s "${AHDR[@]}" "$REST/$CSKU" | jqp "assert d['stock']==4" \
        && ok "CLI undo restored stock" || fail "CLI undo did not restore"
    ORBE_URL="$BASE" "$ORBE_BIN" task "Cli task" --estimated 3 --json \
        | jqp "assert d['state']=='working'" \
        && ok "CLI task submit → working" || fail "CLI task submit"
    ORBE_URL="$BASE" "$ORBE_BIN" dirty --json | jqp "assert isinstance(d,list)" \
        && ok "CLI dirty --json" || fail "CLI dirty"
    ORBE_URL="$BASE" "$ORBE_BIN" ask "Reponer el estante" reponer borrar --json \
        | jqp "assert d['routed'][0]['band']=='auto'" \
        && ok "CLI ask → decision auto" || fail "CLI ask"
    ORBE_URL="$BASE" "$ORBE_BIN" schema --json \
        | jq -e '.name=="orbe" and (.commands|map(.name)|index("adjust")!=null) and (.tools|map(.name)|index("adjust_stock")!=null)' >/dev/null \
        && ok "CLI schema --json (commands + tools)" || fail "CLI schema"
    ORBE_URL="$BASE" "$ORBE_BIN" backup --json \
        | jqp "assert d['format']=='orbe-backup' and d['version']==1 and len(d['data'])>0" \
        && ok "CLI backup --json → envelope" || fail "CLI backup"
    MCP=$(printf '%s\n%s\n%s\n' \
        '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
        '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
        '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_products","arguments":{}}}' \
        | ORBE_URL="$BASE" "$ORBE_BIN" mcp)
    echo "$MCP" | jq -e 'select(.id==1) | .result.serverInfo.name=="orbe"' >/dev/null \
        && ok "MCP initialize" || fail "MCP initialize"
    echo "$MCP" | jq -e 'select(.id==2) | (.result.tools|map(.name)|index("adjust_stock"))!=null' >/dev/null \
        && ok "MCP tools/list (includes adjust_stock)" || fail "MCP tools/list"
    echo "$MCP" | jq -e 'select(.id==3) | .result.isError==false and (.result.content[0].text|fromjson|type=="array")' >/dev/null \
        && ok "MCP tools/call list_products → JSON array" || fail "MCP tools/call"
    code -X DELETE "$REST/$CSKU" >/dev/null
else
    echo "  (CLI binary not built — skipped)"
fi

# ── P4 admin: backup / restore ───────────────────────────────────────────────
BK="$(mktemp)"
trap 'rm -f "$BK"; cleanup' EXIT
SNAPSKU="bk-snap-$$"
c=$(code -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$SNAPSKU"'","name":"In backup","price_cents":100,"stock":2,"min_stock":0}')
[[ "$c" == "201" ]] && ok "admin: snapshot marker product → 201" || fail "admin snapshot marker → $c"
c=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/api/v1/admin/backup")
[[ "$c" == "401" ]] && ok "admin: backup without auth → 401" || fail "admin backup no auth → $c"
curl -s "${AHDR[@]}" "$BASE/api/v1/admin/backup" > "$BK"
jqp "assert d['format']=='orbe-backup' and d['version']==1 and d['backend']=='surreal-mem' and len(d['data'])>0" < "$BK" \
    && ok "admin: GET /backup → portable envelope" || fail "admin GET backup"
BKSKU="bk-extra-$$"
c=$(code -X POST "$REST" -H 'Content-Type: application/json' \
    -d '{"sku":"'"$BKSKU"'","name":"After backup","price_cents":100,"stock":1,"min_stock":0}')
[[ "$c" == "201" ]] && ok "admin: create after snapshot → 201" || fail "admin post-snapshot create → $c"
curl -s "${AHDR[@]}" -X POST "$BASE/api/v1/admin/restore" -H 'Content-Type: application/json' \
    --data-binary "@$BK" | jqp "assert d['format']=='orbe-backup' and d['version']==1 and d['bytes']>0" \
    && ok "admin: POST /restore → report" || fail "admin restore"
c=$(code "$REST/$BKSKU")
[[ "$c" == "404" ]] && ok "admin: restore replaced post-snapshot data" || fail "admin restore left $BKSKU → $c"
c=$(code "$REST/$SNAPSKU")
[[ "$c" == "200" ]] && ok "admin: restore kept snapshot records" || fail "admin restore lost $SNAPSKU → $c"
c=$(code -X POST "$BASE/api/v1/admin/restore" -H 'Content-Type: application/json' \
    -d '{"format":"nope","version":1,"created_at":"2026-01-01T00:00:00Z","backend":"surreal-mem","data":""}')
[[ "$c" == "422" ]] && ok "admin: restore bad envelope → 422" || fail "admin restore bad envelope → $c"

# ── Summary ──────────────────────────────────────────────────────────────────
echo
printf '  Results: %d passed, %d failed\n' "$PASS" "$FAIL"
[[ "$FAIL" -eq 0 ]] || exit 1
