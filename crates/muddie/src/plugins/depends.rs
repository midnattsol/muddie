//! Plugins that need others on: what is switched with each.

use super::Plugin;

/// The plugins to switch for `plugin` to be `on`, `on` itself the last:
/// on, with those it needs that are off, each before what needs it; off,
/// with those on that need it, after. Refused if it needs one there is
/// not.
pub fn switched_with(
    plugins: &[Plugin],
    plugin: &Plugin,
    on: bool,
    is_on: impl Fn(&Plugin) -> bool,
) -> Result<Vec<Plugin>, String> {
    let mut switched: Vec<Plugin> = Vec::new();
    match on {
        true => needed(plugins, plugin, &is_on, &mut switched)?,
        false => {
            let mut going = vec![plugin.clone()];
            // Each that needs one going goes too, until none more does.
            while let Some(more) = (plugins.iter()).find(|other| {
                is_on(other)
                    && !going.iter().any(|gone| gone.id == other.id)
                    && (other.manifest.depends.iter())
                        .any(|named| going.iter().any(|gone| gone.is_named(named)))
            }) {
                going.push(more.clone());
            }
            // Those that need others going first: the last found, first.
            switched.extend(going.into_iter().skip(1).rev());
            switched.push(plugin.clone());
        }
    }
    Ok(switched)
}

/// Puts in `switched` what `plugin` needs that is off, deepest first, and
/// it last.
fn needed(
    plugins: &[Plugin],
    plugin: &Plugin,
    is_on: &impl Fn(&Plugin) -> bool,
    switched: &mut Vec<Plugin>,
) -> Result<(), String> {
    if switched.iter().any(|known| known.id == plugin.id) {
        return Ok(());
    }
    // Put first, so that two that need each other end.
    switched.push(plugin.clone());
    for named in &plugin.manifest.depends {
        let Some(need) = plugins.iter().find(|other| other.is_named(named)) else {
            return Err(crate::i18n::trf(
                "it needs the plugin {0}, which is not installed",
                &[named],
            ));
        };
        // One it needs that cannot run is as one not there.
        let runs = match &need.unread {
            Some(why) => Err(why.clone()),
            None => super::api_fits(need.manifest.api),
        };
        if let Err(why) = runs {
            return Err(crate::i18n::trf(
                "it needs {0}, which cannot run: {1}",
                &[&need.shown_name(), &why],
            ));
        }
        if !is_on(need) {
            needed(plugins, need, is_on, switched)?;
        }
    }
    // It after what it needs.
    let at = switched
        .iter()
        .position(|known| known.id == plugin.id)
        .unwrap_or_default();
    let it = switched.remove(at);
    switched.push(it);
    Ok(())
}

/// How deep each plugin is in what others need, by its folder in lower
/// case: 0 needing none, else one more than the deepest it needs. Those
/// that need each other stop where they meet.
pub fn levels(plugins: &[Plugin]) -> std::collections::HashMap<String, usize> {
    fn level(plugins: &[Plugin], plugin: &Plugin, seen: &mut Vec<String>) -> usize {
        if seen.contains(&plugin.id) {
            return 0;
        }
        seen.push(plugin.id.clone());
        let deepest = (plugin.manifest.depends.iter())
            .filter_map(|named| plugins.iter().find(|other| other.is_named(named)))
            .map(|need| level(plugins, need, seen) + 1)
            .max()
            .unwrap_or_default();
        seen.pop();
        deepest
    }
    (plugins.iter())
        .map(|plugin| {
            (
                plugin.folder().to_lowercase(),
                level(plugins, plugin, &mut Vec::new()),
            )
        })
        .collect()
}
