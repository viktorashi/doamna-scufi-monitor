#![no_std]

use esp_hal::gpio::Input;

#[derive(PartialEq, Debug)]
enum Pozitie {
    InPat,
    InPicioare,
}

impl Default for Pozitie {
    fn default() -> Self {
        Self::InPat
    }
}

impl Pozitie {
    fn switch(mut self) {
        if self == Self::InPat {
            self = Self::InPicioare;
            log::error!("BAA VEZI s-a ridicat Scufileasa in picioare");
        } else {
            self = Self::InPat;
            log::debug!("Scufileasa e {:#?}", self);
        }
        // crash-only design
        save_to_nvs(self)
    }
}

fn save_to_nvs(pozitie: Pozitie) {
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
