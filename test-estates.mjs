import { LuauState } from 'luau-web'
import fs from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'
const read=f=>fs.readFileSync(f,'utf8')
const script=read(process.argv[2] ?? new URL('scripts/vice_estates.luau',import.meta.url))
const rust=read(new URL('src/estates.rs',import.meta.url))
assert.doesNotMatch(script,/ui_kit|draw_rect|on_hud|screen_rect|app_add|label_watch|label_show|text_set|vise\.input|SET_WAYPOINT|COMMIT_BUY|ADD_ITEM|REMOVE_ITEM/)
const items=Array.from(script.matchAll(/\{0x([A-F0-9]{8}), "/g),m=>m[1].toLowerCase())
assert.equal(new Set(items).size,20)
assert.deepEqual(items,Array.from(rust.matchAll(/Garage \{ label: 0x[0-9a-f]{8}, item: 0x([0-9a-f]{8}),/g),m=>m[1]))
assert.ok(!items.includes("01c675fb"))
const photos=items.slice(8)
const photoDir=new URL('scripts/vice_estates_photos/',import.meta.url)
const manifest=read(new URL('origins.csv',photoDir))
assert.equal(photos.length,12)
const photoPaths=photos.map(id=>'vice_estates_photos/'+(id==='242f09fb'?'pt-diablo-roofing':id)+'.png')
for(const path of photoPaths){
  const png=fs.readFileSync(new URL('../'+path,photoDir))
  assert.equal(png.toString('hex',0,8),'89504e470d0a1a0a')
  assert.equal(png.readUInt32BE(16),360,path)
  assert.equal(png.readUInt32BE(20),360,path)
  const digest=createHash("sha256").update(png).digest("hex")
  const row=manifest.split(/\r?\n/).find(line=>line.includes('"'+path.split("/").pop()+'"'))
  assert.ok(row?.endsWith('"'+digest+'"'),path)
}
const vm=await LuauState.createAsync()
const tests=`
local tick,unload,value,calls=nil,nil,nil,0
local app={id=0x67158214,tile_id=0x67158214,label_hash=0xBDE010D8,locked=false,custom=false}
local s={home_active=true,home_fill_active=false,native_overlay_busy=false,home_fill_generation=1,home_clear_generation=1,overlay_token=0}
local busy,inv,qty,cost=false,-1073741822,0,1
local allForSale=false
local messages={}
local vise={
 on_unload=function(f) unload=f end, on_tick=function(f) tick=f end,
 log=function(m) table.insert(messages,m) end,
 story={is_mission_active=function() return busy end},
 storage={set=function(k,v) assert(k=="catalog") value=v return true end},
 gameui={phone={selected_app=function() return app end,screen_state=function() return s end}},
 native={call=function(name,sig,a,b,c)
    calls+=1
    if name=="PLAYER::PLAYER_PED_ID" then return "player" end
    if name=="INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED" then return inv end
    if name=="INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID" then
        assert(a==inv and c==false)
        if allForSale then return "0" end
        if b==0x54B80379 then return qty else return "1" end
    end
    if name=="ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT" then
        assert((allForSale or a==0x54B80379) and b==0)
        return cost
    end
    error(name)
 end}}
${script}
local function focus()
 s.focused_app_kind="stock_app" s.focused_app_id=app.id tick(0.03)
end
local function launch()
 s.focused_app_kind="none" s.focused_app_id=0 tick(0.03)
end
launch() assert(calls==0 and value==nil)
app.locked=true focus() launch() assert(calls==0)
app.locked=false app.custom=true focus() assert(calls==0)
app.custom=false app.label_hash=0 focus() assert(calls==0)
app.label_hash=0xBDE010D8 busy=true focus() assert(calls==0)
local owned="~6B73F22B|~BA1CA319|~3A65E599|~72254FB4|~242F09FB|~BB1C2BF6|~A5E222D4|~03A8C82A|~6A1E2FA5|~82398B06|~5F5294A6"
local offer="g1|54B80379|"..owned
busy=false focus() assert(value==offer)
launch() assert(entered and value==offer)
qty=1 tick(1.1) assert(value=="g1|~54B80379|"..owned)
qty=0 cost=0 tick(1.1) assert(value=="g1|"..owned)
cost=1 inv=-1 tick(1.1) assert(value=="off")
inv=-1073741822 tick(1.1) assert(value==offer)
allForSale=true tick(1.1)
assert(value=="g1|${items.join('|').toUpperCase()}" and #value+14<=256)
allForSale=false
s.home_clear_generation+=1 tick(0.03) assert(value=="off")
focus() launch() s.native_overlay_busy=true tick(0.1) assert(value=="off")
s.native_overlay_busy=false focus() launch() s.home_active=false tick(0.03) assert(value=="off")
s.home_active=true focus() launch()
local photoIds={${photos.map(id=>'"'+id+'"').join(',')}}
local paths={${photoPaths.map(file=>'"'+file+'"').join(',')}}
local loaded,lookups=0,0
local original=native
vise.native.available=function() return true end
vise.native.handle_valid=function(h) return h=="player" end
vise.mm3_64=function(name) return "0x00000000"..string.sub(name,-8) end
vise.joaat=function(name) return string.sub(name,-8) end
vise.gameui.picture_load=function(path,name)
    loaded+=1
    assert(path==paths[loaded] and name=="vice_garage_"..photoIds[loaded])
    return vise.mm3_64(name)
end
native=function(name,sig,a,b,c)
    if name=="GRAPHICS::_IS_TEXTURE_IN_DICT" then
        lookups+=1
        assert(sig=="u64,u32->b" and a=="0x00000000"..b)
        return b~="ba1ca319"
    end
    return original(name,sig,a,b,c)
end
allForSale=true
for i=1,20 do tick(0.1) end
local expected="g1|${items.join('|').toUpperCase()}"
for _,id in ipairs(photoIds) do
    if id~="ba1ca319" then expected..="|@"..string.upper(id) end
end
assert(loaded==12 and lookups==12 and value==expected and #value+14<=384)
unload() assert(value=="off" and not failed)
return "OK - 12 square garage textures, stock app only, 20 garages, full list, owned and unpriced exclusions, signed inventory IDs, mission, overlay, rebuild, close and unload"
`
try {console.log(await vm.loadstring(tests,'estates',true)())}
finally {vm.destroy()}
