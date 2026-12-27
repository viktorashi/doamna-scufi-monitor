#![no_std]

#[derive(PartialEq, Debug)]
pub enum Pozitie {
    InPat,
    InPicioare,
}

impl Default for Pozitie {
    fn default() -> Self {
        Self::InPat
    }
}

impl Pozitie {
    pub fn switch(&mut self) {
        if *self == Self::InPat {
            *self = Self::InPicioare;
            log::error!("BAA VEZI s-a ridicat Scufileasa in picioare");
        } else {
            *self = Self::InPat;
            log::debug!("Scufileasa e {:#?}", self);
        }
        // crash-only design
        save_to_nvs_if_new(self)
    }
}

fn save_to_nvs_if_new(pozitie: &Pozitie) {
    let maybe_old_pozitie = read_last_pozitie_from_nvs();
    //TODO: nu stiu daca chiar are rost asta. poate daca a dat fail scrierea? nu doar supraincarc
    //read-write cycleurile si mai mult cu treaba asta tho? i could just write, and only read back
    //on init
    if let Some(old_pozitie) = maybe_old_pozitie {
        if *pozitie != old_pozitie {
            //salveaza
            unimplemented!()
        }
    }
}

pub fn read_last_pozitie_from_nvs() -> Option<Pozitie> {
    unimplemented!()
}

// #[esp_hal::handler]
//TODO: de unde naiba tin eu minte si iau inapoi state that's chip-wide volatil? am citit ca sunt
//gen 1000 de moduri de tinut chestii in RAM. Unele mai rapide dar care consuma mai mult, altele
//invers etcetc.
//
//
//TODO: should this be an IPC or software interrupt?
// fn handle_preș_inchis(pozitie_scufileasa: Pozitie, buton_preș: Input) -> ! {
//     if pozitie_scufileasa == Pozizitie::InPat {
//         pozitie_scufileasa.switch()
//     } else {
//         // # gen pana se ridica inapoi in pat
//         buton_preș.wait_for_high().await;
//         pozitie_scufileasa.switch()
//     }
// }
//
//
// handlePreșInchis(
// 	if scufleasa == Pozizitie::InPat{
// 		scufileasa.switch()
// 	}
// 	else
// 	{
// 		# gen pana se ridica inapoi in pat
// 		await PreșDeschis()
// 		scufileasa.switch()
// 	}
// )
