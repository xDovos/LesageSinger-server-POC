mod parts;

use spacetimedb::{reducer, table, Identity, ReducerContext, Table};

#[table(accessor = admin_user, private)]
pub struct AdminUser {
    #[primary_key]
    pub identity: Identity
}

#[reducer]
pub fn add_admin(ctx:&ReducerContext, id: Identity)-> Result<(),String> {
    if ctx.db.admin_user().identity().find(ctx.sender()).is_none(){
        return Err(format!("Unauthorized try to call 'add_admin' by {}", ctx.sender()))
    }
    if ctx.db.admin_user().identity().find(id).is_some() {
        return Ok(())
    }
    ctx.db.admin_user().insert(AdminUser{identity: id});
    Ok(())
}

#[reducer]
pub fn remove_admin(ctx:&ReducerContext, id: Identity)-> Result<(),String> {
    if ctx.db.admin_user().identity().find(ctx.sender()).is_none() {
        return Err(format!("Unauthorized try to call 'remove_admin' by {}", ctx.sender()))

    }
    if ctx.db.admin_user().identity().find(id).is_none() {
        return Ok(())
    }
    ctx.db.admin_user().identity().delete(id);
    Ok(())
}

#[reducer(init)]
pub fn init(ctx: &ReducerContext) {
    ctx.db.admin_user().insert(AdminUser{ identity: ctx.sender() });
    // Called when the module is initially published
}

#[reducer(client_connected)]
pub fn identity_connected(_ctx: &ReducerContext) {
    // Called everytime a new client connects
}

#[reducer(client_disconnected)]
pub fn identity_disconnected(_ctx: &ReducerContext) {
    // Called everytime a client disconnects
}

