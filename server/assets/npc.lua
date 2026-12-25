-- npc.lua : script statique bevy_mod_scripting.
-- Rust appelle on_update(dt) à chaque frame. Le script interroge
-- lui-même le monde (world.query) et modifie les composants.
-- Il ne déplace jamais Position : il pousse Velocity, la physique fait le reste.
--
-- Axes : Position est [x, y, z] avec y = VERTICAL (gravité). Le NPC se déplace
-- donc sur x (indice 1) et z (indice 3). Percu utilise x et z.

local bms   = import_namespace("bms")
local world = bms.world

local function type_de(nom)
    local t = world.get_type_by_name("shared::" .. nom)
    assert(t, "type introuvable : shared::" .. nom ..
              " (register_type ? #[reflect(Component)] ? nom du crate ?)")
    return t
end

local Position = type_de("Position")
local Velocity = type_de("Velocity")
local Identite = type_de("Identite")
local Traits   = type_de("Traits")
local Besoins  = type_de("Besoins")
local Savoir   = type_de("Savoir")
local Cerveau  = type_de("Cerveau")
local Percu    = type_de("Percu")

local X, Z = 1, 3                -- indices dans le tableau [x, y, z]
local HAUT = 60                  -- trait "haut" à partir de 60 (échelle 0-100)
local SEUIL_FATIGUE = 20         -- s'endort sous ce niveau d'énergie
local SEUIL_REPOS = 90           -- se réveille à ce niveau
local VITESSE = 3.0              -- vitesse horizontale visée, unités par SECONDE
local FORCE_MAX = 3.0            -- ajout max à Velocity par tick, à pleine énergie
local FORCE_MIN = 0.25           -- part de FORCE_MAX qui reste à énergie 0
local PORTEE = 1.5               -- distance à laquelle il "atteint" sa cible
local DUREE_UNITE = 0.5          -- les taux et durées ci-dessous sont exprimés par 0,5 s
local T = 0                      -- unités écoulées depuis le dernier appel
local errance = {}               -- direction d'errance gardée par NPC
local METABOLISME = 0.25         -- 1 = rythme d'origine, plus petit = plus lent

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
    for i = 1, #liste do
        if liste[i] == valeur then return true end
    end
    return false
end

local function distance(ax, az, bx, bz)
    local dx, dz = ax - bx, az - bz
    return math.sqrt(dx * dx + dz * dz)
end

-- objet le plus proche (objets plats {x, z, ...}) ; pos = tableau [x, y, z]
local function plus_proche(liste, pos, filtre)
    local meilleur, dmin
    local px, pz = pos[X], pos[Z]
    for _, o in ipairs(liste) do
        if filtre(o) then
            local d = distance(px, pz, o.x, o.z)
            if not dmin or d < dmin then meilleur, dmin = o, d end
        end
    end
    return meilleur
end

-- poussée disponible, proportionnelle à l'énergie
local function force_dispo(n)
    local ratio = math.max(0, math.min(1, n.besoins.energie / 100))
    return FORCE_MAX * (FORCE_MIN + (1 - FORCE_MIN) * ratio)
end

-- choisit la vitesse voulue vers (cx, cz) ; renvoie true une fois à portée
local function approcher(n, cx, cz)
    local px, pz = n.pos[X], n.pos[Z]
    local d = distance(px, pz, cx, cz)
    if d <= PORTEE + 0.1 then return true end
    local reste = d - PORTEE
    -- ralentit à l'approche pour ne pas dépasser la cible
    local v = math.min(VITESSE, reste)
    n.vx = (cx - px) / d * v
    n.vz = (cz - pz) / d * v
    return false
end

-- ajoute à Velocity une poussée limitée vers la vitesse voulue (freine si 0).
-- y n'est pas touché : la gravité reste à la physique.
local function pousser(n)
    local dvx, dvz = n.vx - n.vel[X], n.vz - n.vel[Z]
    local norme = math.sqrt(dvx * dvx + dvz * dvz)
    if norme == 0 then return end
    local k = math.min(1, force_dispo(n) / norme)
    n.vel[X] = n.vel[X] + dvx * k
    n.vel[Z] = n.vel[Z] + dvz * k
end

-- ---------- lecture des résultats de requête ----------
-- Une ligne de résultat = l'entité + ses composants dans l'ordre de la requête.
-- On essaie r:components() ; sinon on lit r[2], r[3]... (r[1] = entité).
local function composants(r, n)
    local ok, liste = pcall(function() return r:components() end)
    if ok and liste then return liste end
    local t = {}
    for i = 1, n do t[i] = r[i + 1] end
    return t
end

local function lire_npc(r)
    local c = composants(r, 7)
    return { pos = c[1][1],          -- le tableau [x, y, z] du tuple struct Position
             id = c[2], traits = c[3], besoins = c[4],
             savoir = c[5], cerveau = c[6],
             vel = c[7][1],          -- le tableau [x, y, z] de Velocity
             vx = 0, vz = 0 }        -- vitesse voulue ce tick (0 = s'arrêter)
end

local function lire_monde(resultats)
    local monde = { nourritures = {}, animaux = {} }
    for _, r in ipairs(resultats) do
        local p = composants(r, 1)[1]
        local o = { ref = p, genre = p.genre, espece = p.espece, nom = p.nom,
                    sexe = p.sexe, adulte = p.adulte, x = p.x, z = p.z,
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
    b.faim = math.min(100, b.faim + (dort and 0.5 or 1) * METABOLISME * T)
    if not dort then b.energie = math.max(0, b.energie - 0.5 * METABOLISME * T) end
    if c.pause_temps > 0 then
        c.pause_temps = c.pause_temps - T
        if c.pause_temps <= 0 then c.pause_nom = "" end
    end
end

local function se_nourrir(n, monde)
    local regime = n.savoir.regime
    local repas = plus_proche(monde.nourritures, n.pos, function(f)
        return f.ref.valeur > 0 and contient(regime, f.genre)
    end)
    if not repas then   -- rien en vue : il erre dans une direction au hasard
        local e = errance[n.id.nom]
        if not e or e.reste <= 0 then   -- nouvelle direction toutes les 2 s
            e = { angle = math.random() * 2 * math.pi, reste = 4 }
            errance[n.id.nom] = e
        end
        e.reste = e.reste - T
        n.vx = math.cos(e.angle) * VITESSE
        n.vz = math.sin(e.angle) * VITESSE
        return agir(n, Etat.CHERCHER, 2 * T)
    end
    if not approcher(n, repas.x, repas.z) then
        return agir(n, Etat.CHERCHER, 2 * T)
    end
    n.besoins.faim = math.max(0, n.besoins.faim - repas.valeur)
    repas.ref.valeur = 0   -- consommée : le côté Rust supprime l'entité
    return agir(n, Etat.MANGER, 1)
end

local function courtiser(n, f)
    if not approcher(n, f.x, f.z) then
        return agir(n, Etat.COURTISER, 2 * T)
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
    approcher(n, a.x, a.z)
    if c.obs_espece ~= a.espece then c.obs_espece, c.obs_temps = a.espece, 0 end
    c.obs_temps = c.obs_temps + T
    if c.obs_temps >= 10 then          -- assez observé : l'espèce devient connue
        n.savoir.connaissances:push(a.espece)
        c.obs_espece, c.obs_temps = "", 0
    end
    return agir(n, Etat.SUIVRE, 2 * T)
end

local function delai_avant_attaque(agressivite)
    -- agressivité 60 -> 5 ticks, 80 -> 3 ticks, 100 -> 1 tick
    return math.max(1, math.floor((110 - agressivite) / 10 + 0.5))
end

local function menacer(n, a)
    local c = n.cerveau
    if a.nom ~= c.cible then c.cible, c.chrono_menace = a.nom, 0 end
    c.chrono_menace = c.chrono_menace + T
    if c.chrono_menace <= delai_avant_attaque(n.traits.agressivite) then
        return agir(n, Etat.MENACER, 1 * T)
    end
    approcher(n, a.x, a.z)
    return agir(n, Etat.ATTAQUER, 5 * T)
end

-- ---------- décision d'un NPC pour un tick ----------
local function tick(n, monde)
    local b, c, t = n.besoins, n.cerveau, n.traits
    metabolisme(n)

    -- 1. Sommeil : prioritaire, jusqu'au seuil de repos
    if c.etat == Etat.DORMIR then
        b.energie = math.min(100, b.energie + 8 * T)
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

-- ---------- point d'entrée appelé par Rust ----------
function on_update(dt)       -- dt : métabolisme et durées seulement, pas le déplacement
    T = (dt or 0) / DUREE_UNITE

    local npcs = world.query()
        :component(Position):component(Identite):component(Traits)
        :component(Besoins):component(Savoir):component(Cerveau)
        :component(Velocity)
        :build()
    if #npcs == 0 then return end

    local monde = lire_monde(world.query():component(Percu):build())
    for _, r in ipairs(npcs) do
        local n = lire_npc(r)
        tick(n, monde)
        pousser(n)       -- aussi quand il dort ou attend : il freine
    end
end