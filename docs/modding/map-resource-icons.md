# Resource map icons

Declare the PNG in the resource's `files` list. Register it once in the
client script, then pass the returned sprite to `map.marks`.

```luau
local sprite = map.icon and map.icon("meet", "icons/meet.png")
map.marks({{
    x = 10, y = 20, z = 30, kind = "place", label = "Meet",
    icon = sprite or "blip_race"
}})
```

Only files in the calling resource are accepted. PNGs are limited to
300 KiB and 256 pixels per side. Each resource can register up to eight
icons; the client has 10 spare slots in total. Icons are converted when
registered and are restored when the resource stops. Reusing a name with
different PNG bytes requires removing it first with `map.icon(name, nil)`.

If registration fails, use the built-in sprite in the example. While the
game's dictionary is unavailable, `map.marks` also uses the mark kind's
built-in sprite. The game draws the PNG's alpha shape with the blip style's
colour. The script must share the resource and mark data with each client
that should see it.
