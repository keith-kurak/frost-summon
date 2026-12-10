use exact_game::{Sim, Visible};
use frost_summon_logic::{FrostSummon, Mirror, Options, Show};
use frost_summon_logic::{DONE, MENU_MAIN, MENU_SUMMON, OVERDRIVE, READY, SUMMON, SUMMONED};

fn scene(game: &Sim<FrostSummon>) -> u32 {
    game.world().resource::<Show>().scene
}

/// The whole show: the command starts the summon, the summon ends with the
/// spirit on the field, the command starts the finishing move, and it ends.
#[test]
fn the_show_runs_from_the_menu_to_the_end() {
    let mut game = exact_game::sim_with_art!(Options::default()).unwrap();
    game.run(200.);
    assert_eq!(scene(&game), READY);
    assert!(!game.get::<Visible>("spirit").unwrap().0);

    assert!(game.get::<Visible>("tarn").unwrap().0);
    // Another command does nothing: move up to Attack and choose it.
    game.tap("ArrowUp");
    game.run(200.);
    game.tap("Space");
    game.run(200.);
    assert_eq!(scene(&game), READY);
    assert_eq!(game.world().resource::<Show>().menu, MENU_MAIN);
    // Summon opens the list of spirits; the spirit starts the show.
    game.tap("ArrowDown");
    game.run(200.);
    game.tap("Space");
    game.run(200.);
    assert_eq!(scene(&game), READY);
    assert_eq!(game.world().resource::<Show>().menu, MENU_SUMMON);
    game.tap("Space");
    game.run(100.);
    assert_eq!(scene(&game), SUMMON);
    // A second press during the show does nothing.
    game.tap("Space");

    // The mirror shot: the whole frame is broken into shards.
    // The other two run off and are gone.
    game.run(1_000.);
    assert!(game.get::<exact_game::Transform>("tarn").unwrap().position.x > 6.0);
    game.run(1_000.);
    assert!(!game.get::<Visible>("tarn").unwrap().0);
    game.run(18_400.);
    assert_eq!(game.world().resource::<Show>().shot, 9);
    assert_eq!(game.world().resource::<Mirror>().amount, 1.0);
    // Then the ice flies: the mirror is gone and shards are in the air.
    game.run(2_000.);
    assert_eq!(game.world().resource::<Mirror>().amount, 0.0);
    assert!(game.get::<Visible>("shard-0").unwrap().0);

    game.run(8_000.);
    assert_eq!(scene(&game), SUMMONED);
    assert!(game.get::<Visible>("spirit").unwrap().0);

    game.tap("Enter");
    game.run(100.);
    assert_eq!(scene(&game), OVERDRIVE);
    // Just after the snap: its ripple shows and the beast is still in the ice.
    game.run(20_400.);
    assert!(game.get::<Visible>("snap").unwrap().0);
    assert!(game.get::<Visible>("ice-0").unwrap().0);
    // The ice breaks and the damage shows.
    game.run(1_600.);
    assert!(!game.get::<Visible>("ice-0").unwrap().0);
    assert_eq!(
        game.world().published("damage").unwrap().as_str(),
        Some("24816")
    );
    // The blow kills the beast; the victory follows.
    game.run(6_000.);
    assert_eq!(scene(&game), DONE);
    assert!(!game.get::<Visible>("beast").unwrap().0);
    assert_eq!(game.world().resource::<Show>().shot, 40);
}
