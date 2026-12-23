-- npc.lua : script statique bevy_mod_scripting.
-- Il déclare UN système (npc_system). Bevy lui passe les composants de tous
-- les NPC (première requête) et des objets perçus (deuxième requête).

local bms = import_namespace("bms")
local world = bms.world

-- Les noms de types sont ceux du crate Rust (voir src/main.rs)
local Position = world.get_type_by_name("npc_sim::Position")
local Identite = world.get_type_by_name("npc_sim::Identite")
local Traits   = world.get_type_by_name("npc_sim::Traits")
local Besoins  = world.get_type_by_name("npc_sim::Besoins")
local Savoir   = world.get_type_by_name("npc_sim::Savoir")
local Cerveau  = world.get_type_by_name("npc_sim::Cerveau")
local Percu    = world.get_type_by_name("npc_sim::Percu")

local HAUT = 60            -- à partir de cette valeur, un trait est "haut" (0-100)
local SEUIL_FATIGUE = 20   -- s'endort sous ce niveau d'énergie
local SEUIL_REPOS = 90     -- se réveille à ce niveau
local VITESSE, PORTEE = 1.0, 1.0

local Etat = {
    INACTIF     = "ne fait rien",
    CHERCHER    = "cherche à manger",
    MANGER      = "mange",
    DORMIR      = "dort",
    COURTISER   = "approche une femelle",
    REPRODUIRE  = "se reproduit",
    CONTRAINDRE = "tente de forcer l'accouplement",
    RESIGNE     = "se résigne",
    SUIVRE      = "suit un animal inconnu",
    MENACER     = "menace",
    ATTAQUER    = "attaque",
}

-- ---------- utilitaires ----------
local function contient(liste, valeur)
    for _, v in pairs(liste) do
        if v == valeur then return true end
    end
    return false
end

local function distance(ax, ay, bx, by)
    local dx, dy = ax - bx, ay - by
    return math.sqrt(dx * dx + dy * dy)
end

local function plus_proche(liste, pos, filtre)
    local meilleur, dmin
    for _, o in ipairs(liste) do
        if filtre(o) then
            local d = distance(pos.x, pos.y, o.x, o.y)
            if not dmin or d < dmin then meilleur, dmin = o, d end
        end
    end
    return meilleur
end

-- avance d'un pas vers (cx, cy) ; renvoie true une fois à portée
local function approcher(pos, cx, cy)
    local d = distance(pos.x, pos.y, cx, cy)
    if d <= PORTEE + 0.001 then return true end
    local pas = math.min(VITESSE, d - PORTEE)
    pos.x = pos.x + (cx - pos.x) / d * pas
    pos.y = pos.y + (cy - pos.y) / d * pas
    return false
end

-- ---------- lecture des composants ----------
-- résultat de requête : [1] = entité, puis les composants dans l'ordre de la requête
local function lire_npc(r)
    return { entite = r[1], pos = r[2], id = r[3], traits = r[4],
             besoins = r[5], savoir = r[6], cerveau = r[7] }
end

local function lire_monde(resultats)
    local monde = { nourritures = {}, animaux = {} }
    for _, r in ipairs(resultats) do
        local p = r[2]
        local o = { ref = p, genre = p.genre, espece = p.espece, nom = p.nom,
                    sexe = p.sexe, adulte = p.adulte, x = p.x, y = p.y,
                    valeur = p.valeur, receptivite = p.receptivite, force = p.force }
        if p.categorie == "nourriture" then
            table.insert(monde.nourritures, o)
        elseif p.categorie == "animal" then
            table.insert(monde.animaux, o)
        end
    end
    return monde
end

-- ---------- comportements ----------
local function agir(n, etat, cout)
    n.cerveau.etat = etat
    n.besoins.energie = math.max(0, n.besoins.energie - cout)
    return etat
end

local function metabolisme(n)
    local c, b = n.cerveau, n.besoins
    local dort = c.etat == Etat.DORMIR
    b.faim = math.min(100, b.faim + (dort and 0.5 or 1))
    if not dort then b.energie = math.max(0, b.energie - 0.5) end
    if c.pause_temps > 0 then
        c.pause_temps = c.pause_temps - 1
        if c.pause_temps == 0 then c.pause_nom = "" end
    end
end

local function se_nourrir(n, monde)
    local regime = n.savoir.regime
    local repas = plus_proche(monde.nourritures, n.pos, function(f)
        return f.ref.valeur > 0 and contient(regime, f.genre)
    end)
    if not repas then   -- rien en vue : il erre
        n.pos.x = n.pos.x + math.random() * 2 - 1
        n.pos.y = n.pos.y + math.random() * 2 - 1
        return agir(n, Etat.CHERCHER, 2)
    end
    if not approcher(n.pos, repas.x, repas.y) then
        return agir(n, Etat.CHERCHER, 2)
    end
    n.besoins.faim = math.max(0, n.besoins.faim - repas.valeur)
    repas.ref.valeur = 0   -- consommée : le côté Rust la supprime
    return agir(n, Etat.MANGER, 1)
end

local function courtiser(n, f)
    if not approcher(n.pos, f.x, f.y) then
        return agir(n, Etat.COURTISER, 2)
    end
    n.cerveau.pause_nom, n.cerveau.pause_temps = f.nom, 50   -- évite de la solliciter en boucle
    if math.random() < f.receptivite then
        return agir(n, Etat.REPRODUIRE, 15)
    end
    local agr = n.traits.agressivite
    if agr >= HAUT then
        -- la femelle peut résister ou fuir : réussite selon le rapport de force
        n.cerveau.dernier_succes = math.random() < agr / (agr + f.force)
        return agir(n, Etat.CONTRAINDRE, 20)
    end
    return agir(n, Etat.RESIGNE, 0)
end

local function suivre(n, a)
    local c = n.cerveau
    approcher(n.pos, a.x, a.y)
    if c.obs_espece ~= a.espece then c.obs_espece, c.obs_temps = a.espece, 0 end
    c.obs_temps = c.obs_temps + 1
    if c.obs_temps >= 10 then          -- assez observé : l'espèce devient connue
        n.savoir.connaissances:push(a.espece)
        c.obs_espece, c.obs_temps = "", 0
    end
    return agir(n, Etat.SUIVRE, 2)
end

local function delai_avant_attaque(agressivite)
    -- agressivité 60 -> 5 ticks, 80 -> 3 ticks, 100 -> 1 tick
    return math.max(1, math.floor((110 - agressivite) / 10 + 0.5))
end

local function menacer(n, a)
    local c = n.cerveau
    if a.nom ~= c.cible then c.cible, c.chrono_menace = a.nom, 0 end
    c.chrono_menace = c.chrono_menace + 1
    if c.chrono_menace <= delai_avant_attaque(n.traits.agressivite) then
        return agir(n, Etat.MENACER, 1)
    end
    approcher(n.pos, a.x, a.y)
    return agir(n, Etat.ATTAQUER, 5)
end

-- ---------- décision d'un NPC pour un tick ----------
local function tick(n, monde)
    local b, c, t = n.besoins, n.cerveau, n.traits
    metabolisme(n)

    -- 1. Sommeil : prioritaire, jusqu'au seuil de repos
    if c.etat == Etat.DORMIR then
        b.energie = math.min(100, b.energie + 8)
        if b.energie < SEUIL_REPOS then return c.etat end
    elseif b.energie <= SEUIL_FATIGUE then
        c.etat = Etat.DORMIR
        return c.etat
    end

    local affame = b.faim >= t.tolerance_faim
    local inconnu = plus_proche(monde.animaux, n.pos, function(a)
        return a.espece ~= n.id.espece and not contient(n.savoir.connaissances, a.espece)
    end)
    local femelle = plus_proche(monde.animaux, n.pos, function(a)
        return a.espece == n.id.espece and a.sexe == "F" and a.adulte
            and not (c.pause_temps > 0 and c.pause_nom == a.nom)
    end)

    -- 2. Animal inconnu : l'agressivité passe avant tout
    if inconnu and t.agressivite >= HAUT then return menacer(n, inconnu) end
    c.cible, c.chrono_menace = "", 0

    -- 3. Femelle : la libido tranche entre faim et désir
    if femelle and t.libido > 0 and (not affame or t.libido > b.faim) then
        return courtiser(n, femelle)
    end

    -- 4. Faim
    if affame then return se_nourrir(n, monde) end

    -- 5. Curiosité (basse : il continue son chemin)
    if inconnu and t.curiosite >= HAUT then return suivre(n, inconnu) end

    -- 6. Rien à faire : seul le métabolisme tourne
    c.etat = Etat.INACTIF
    return c.etat
end

-- ---------- le système appelé par Bevy ----------
-- npcs   : une ligne par entité possédant Position+Identite+Traits+Besoins+Savoir+Cerveau
-- percus : une ligne par entité possédant Percu
function npc_system(npcs, percus)
    local monde = lire_monde(percus)
    for _, r in ipairs(npcs) do
        tick(lire_npc(r), monde)
    end
end

function on_script_loaded()
    world.add_system(
        world.get_schedule_by_name("FixedUpdate"),
        bms.system_builder("npc_system", bms.ScriptAttachment.new_static_script(bms.current_script()))
            :query(world.query()
                :component(Position):component_read(Identite):component_read(Traits)
                :component(Besoins):component(Savoir):component(Cerveau))
            :query(world.query():component(Percu))
    )
end