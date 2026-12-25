use bevy::asset::Handle;
use bevy::prelude::{default, AssetServer, Commands, Reflect, Res};
use bevy_mod_scripting::bindings::ScriptValue;
use bevy_mod_scripting::prelude::{callback_labels, LuaScriptingPlugin, ScriptAsset, ScriptAttachment, RunScriptCallback, AttachScript};
use shared::{Besoins, Cerveau, DeltaTime, Identite, Percu, Position, Savoir, Traits, Velocity};

#[derive(bevy::prelude::Resource)]
pub struct NPCScript(Handle<ScriptAsset>);

pub fn spawn_npc(asset_server: Res<AssetServer>, mut commands: Commands) {
    let handle  = asset_server.load::<ScriptAsset>("npc.lua");

    commands.queue(AttachScript::<LuaScriptingPlugin>::new(
        ScriptAttachment::StaticScript(handle.clone()),
    ));

    commands.spawn((
        Position::default(),
        Identite { nom: "Rok".into(), espece: "loup".into() },
        Traits { libido: 50.0, curiosite: 70.0, agressivite: 30.0, tolerance_faim: 40.0 },
        Besoins { energie: 100.0, faim: 0.0 },
        Savoir { regime: vec!["viande".into()], connaissances: vec![] },
        Cerveau::default(),
        Velocity::default()
    ));

    commands.spawn(Percu {
        categorie: "nourriture".into(), genre: "viande".into(),
        valeur: 40.0, x: 6.0, z: 0.0, ..default()
    });
    commands.spawn(Percu {
        categorie: "animal".into(), espece: "loup".into(), nom: "Lia".into(),
        sexe: "F".into(), adulte: true, x: -5.0, z: 3.0,
        receptivite: 0.5, force: 50.0, ..default()
    });
    commands.spawn(Percu {
        categorie: "animal".into(), espece: "cerf".into(), nom: "Cerf".into(),
        sexe: "M".into(), adulte: true, x: 4.0, z: -4.0, ..default()
    });

    commands.insert_resource(NPCScript(handle));
}

callback_labels!(OnUpdate => "on_update");

#[derive(Reflect)]
pub struct MyReflectType;

pub fn run_on_update(mut commands: Commands, script: Res<NPCScript>, dt: Res<DeltaTime>) {
    commands.queue(
        RunScriptCallback::<LuaScriptingPlugin>::new(
            ScriptAttachment::StaticScript(script.0.clone()),
            OnUpdate.into(),
            vec![ScriptValue::Float(dt.0.clone())],
            false,
        ).with_send_errors(true),
    );
}