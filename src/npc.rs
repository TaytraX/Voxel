use bevy::prelude::{AssetServer, Commands, Entity, Handle, Query, Reflect, Res, Resource, Without};
use bevy_mod_scripting::prelude::{callback_labels, AttachScript, LuaScriptingPlugin, ScriptAsset, ScriptAttachment, RunScriptCallback, ScriptValue};
use shared::Position;
use crate::Sender;

#[derive(Resource)]
pub struct NpcScript(Handle<ScriptAsset>);

pub fn load_script(asset_server: Res<AssetServer>, mut commands: Commands) {
    let handle = asset_server.load::<ScriptAsset>("d.lua");
    commands.queue(AttachScript::<LuaScriptingPlugin>::new(
        ScriptAttachment::StaticScript(handle.clone()),
    ));
    commands.insert_resource(NpcScript(handle));
}

callback_labels!(OnUpdate => "on_update");

#[derive(Reflect)]
pub struct MyReflectType;

pub fn run_on_update(entities: Query<Entity, Without<Sender>>, script: Res<NpcScript>, mut commands: Commands) {
    for npc in entities.iter() {
        commands.queue(
            RunScriptCallback::<LuaScriptingPlugin>::new(
                ScriptAttachment::StaticScript(script.0.clone()),
                OnUpdate.into(),
                vec![ScriptValue::Integer(npc.to_bits() as i64)],
                false,
            ).with_send_errors(true),
        );
    }
}