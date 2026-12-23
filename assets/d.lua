function on_update(id)
    local world = import_namespace("bms").world
    local e = world.query()
                  :component(Position)
end