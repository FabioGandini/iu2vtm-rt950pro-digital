//! The country a callsign was issued in, and the way there: the FT8 screen's two-letter code, name, distance and
//! bearing. The prefixes are the ITU's allocations, with the places apart that amateurs count apart (the Canary
//! Islands, Hawaii, Scotland). A call this table doesn't know has no country, rather than a guessed one.

use crate::sat::fmath::{atan2, deg, rad, sin_cos, sqrt};

/// One place: the ISO 3166 code (Kosovo's XK; the UN's and the Order of Malta's made up) and a name of at most
/// [`NAME_MAX`] characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Country {
    pub code: &'static str,
    pub name: &'static str,
}

pub const NAME_MAX: usize = 15;

/// A line a place: `code`, name, `|`, its prefixes. `DA-DR` is a range of the last character. The longest prefix that
/// fits a call wins. One string: a table of slices would cost twice as much flash.
const PLACES: &str = "\
ADAndorra|C3
AEUAE|A6
AFAfghanistan|T6,YA
AGAntigua|V2
AIAnguilla|VP2E
ALAlbania|ZA
AMArmenia|EK
AOAngola|D2-D3
ARArgentina|AY-AZ,LO-LW,L2-L9
ASAmerican Samoa|KH8,AH8,NH8,WH8
ATAustria|OE
AUAustralia|AX,VH-VN,VZ
AWAruba|P4
AXAland Islands|OH0,OF0,OG0,OI0
AZAzerbaijan|4J-4K
BABosnia|E7
BBBarbados|8P
BDBangladesh|S2-S3
BEBelgium|ON-OT
BFBurkina Faso|XT
BGBulgaria|LZ
BHBahrain|A9
BIBurundi|9U
BJBenin|TY
BLSt Barthelemy|FJ
BMBermuda|VP9
BNBrunei|V8
BOBolivia|CP
BQBonaire|PJ4
BQSaba, Statia|PJ5-PJ6
BRBrazil|PP-PY,ZV-ZZ
BSBahamas|C6
BTBhutan|A5
BVBouvet|3Y
BWBotswana|A2,8O
BYBelarus|EU-EW
BZBelize|V3
CACanada|CF-CK,CY-CZ,VA-VG,VO,VX-VY,XJ-XO
CCCocos Islands|VK9C
CDDR Congo|9O-9T
CFCentral Africa|TL
CGCongo|TN
CHSwitzerland|HB,HE
CIIvory Coast|TU
CKCook Islands|E5
CLChile|CA-CE,XQ-XR,3G
CMCameroon|TJ
CNChina|B,XS,3H-3U
COColombia|HJ-HK,5J-5K
CRCosta Rica|TE,TI
CUCuba|CL-CM,CO,T4
CVCape Verde|D4
CWCuracao|PJ2
CXChristmas I.|VK9X
CYCyprus|5B,C4,H2,P3
CYUK bases Cyprus|ZC4
CZCzechia|OK-OL
DEGermany|DA-DR,Y2-Y9
DJDjibouti|J2
DKDenmark|OU-OW,OZ,5P-5Q
DMDominica|J7
DODominican Rep.|HI
DZAlgeria|7R,7T-7Y
ECEcuador|HC-HD
ECGalapagos|HC8,HD8
EEEstonia|ES
EGEgypt|SU,SSA-SSM,6A-6B
EHWestern Sahara|S0
EREritrea|E3
ESSpain|AM-AO,EA-EH
ESBalearic Is.|EA6,EB6,EC6,ED6,EE6,EF6,EG6,EH6,AM6,AN6,AO6
ESCeuta, Melilla|EA9,EB9,EC9,ED9,EE9,EF9,EG9,EH9,AM9,AN9,AO9
ETEthiopia|ET,9E-9F
FIFinland|OF-OI,OJ
FIMarket Reef|OJ0
FJFiji|3D2,3DN-3DZ
FKFalklands|VP8
FMMicronesia|V6
FOFaroe Islands|OY
FRFrance|F,HW-HY,TH,TM,TP-TQ,TV-TW
FRCorsica|TK
FRFrench overseas|FT,TO,TX
GAGabon|TR
GBEngland|G,M,2E
GBUnited Kingdom|GB
GBScotland|GM,GS,MM,MS,2M
GBWales|GW,GC,MW,MC,2W
GBN. Ireland|GI,GN,MI,MN,2I
GDGrenada|J3
GEGeorgia|4L
GFFrench Guiana|FY
GGGuernsey|GU,GP,MU,MP,2U
GHGhana|9G
GIGibraltar|ZB2,ZG
GLGreenland|OX,XP
GMGambia|C5
GNGuinea|3X
GPGuadeloupe|FG
GQEq. Guinea|3C
GRGreece|SV-SZ,J4
GRCrete|SV9,SW9,SX9,SY9,SZ9,J49
GRDodecanese|SV5,SW5,SX5,SY5,SZ5,J45
GTGuatemala|TD,TG
GUGuam|KH2,AH2,NH2,WH2
GWGuinea-Bissau|J5
GYGuyana|8R
HKHong Kong|VR
HNHonduras|HQ-HR
HRCroatia|9A
HTHaiti|HH,4V
HUHungary|HA,HG
ICCanary Islands|EA8,EB8,EC8,ED8,EE8,EF8,EG8,EH8,AM8,AN8,AO8
IDIndonesia|JZ,PK-PO,YB-YH,7A-7I,8A-8I
IEIreland|EI-EJ
ILIsrael|4X,4Z
IMIsle of Man|GD,GT,MD,MT,2D
INIndia|AT-AW,VT-VW,8T-8Y
INAndaman Is.|VU4
INLakshadweep|VU7
IOChagos|VQ9
IQIraq|HN,YI
IRIran|EP-EQ,9B-9D
ISIceland|TF
ITItaly|I
ITSardinia|IS0,IM0
JEJersey|GJ,GH,MJ,MH,2J
JMJamaica|6Y
JOJordan|JY
JPJapan|JA-JS,7J-7N,8J-8N
JPOgasawara|JD1
KEKenya|5Y-5Z
KGKyrgyzstan|EX
KHCambodia|XU
KIKiribati|T3
KMComoros|D6
KNSt Kitts, Nevis|V4
KPNorth Korea|HM,P5-P9
KRSouth Korea|HL,DS-DT,D7-D9,6K-6N
KWKuwait|9K
KYCayman Islands|ZF
KZKazakhstan|UN-UQ
LALaos|XW
LBLebanon|OD
LCSt Lucia|J6
LILiechtenstein|HB0,HB3Y,HBL
LKSri Lanka|4P-4S
LRLiberia|A8,D5,EL,5L-5M,6Z
LSLesotho|7P
LTLithuania|LY
LULuxembourg|LX
LVLatvia|YL
LYLibya|5A
MAMorocco|CN,5C-5G
MCMonaco|3A
MDMoldova|ER
MEMontenegro|4O
MFSt Martin|FS
MGMadagascar|5R-5S,6X
MHMarshall Is.|V7
MKNorth Macedonia|Z3
MLMali|TZ
MMMyanmar|XY-XZ
MNMongolia|JT-JV
MOMacao|XX
MPN. Mariana Is.|KH0,AH0,NH0,WH0
MQMartinique|FM
MRMauritania|5T
MSMontserrat|VP2M
MTMalta|9H
MUMauritius|3B
MURodrigues|3B9
MVMaldives|8Q
MWMalawi|7Q
MXMexico|XA-XI,4A-4C,6D-6J
MYMalaysia|9M,9W
MYEast Malaysia|9M6,9M8,9W6,9W8
MZMozambique|C8-C9
NANamibia|V5
NCNew Caledonia|FK
NENiger|5U
NFNorfolk Island|VK9N
NGNigeria|5N-5O
NINicaragua|HT,YN,H6-H7
NLNetherlands|PA-PI
NONorway|LA-LN
NPNepal|9N
NRNauru|C2
NUNiue|E6
NZNew Zealand|ZK-ZM
OMOman|A4
PAPanama|HO-HP,H3,H8-H9,3E-3F
PEPeru|OA-OC,4T
PFFr. Polynesia|FO
PGPapua N. Guinea|P2
PHPhilippines|DU-DZ,4D-4I
PKPakistan|AP-AS,6P-6S
PLPoland|HF,SN-SR,3Z
PMSt Pierre|FP
PNPitcairn|VP6
PRPuerto Rico|KP3-KP4,NP3-NP4,WP3-WP4
PSPalestine|E4
PTPortugal|CQ-CT
PTAzores|CU,CQ8,CR8,CS8,CT8
PTMadeira|CQ3,CR3,CS3,CT3,CQ9,CR9,CS9,CT9
PWPalau|T8
PYParaguay|ZP
QAQatar|A7
REReunion|FR
RORomania|YO-YR
RSSerbia|YT-YU
RURussia|R,UA-UI
RWRwanda|9X
SASaudi Arabia|HZ,7Z,8Z
SBSolomon Is.|H4
SCSeychelles|S7
SDSudan|ST,SSN-SSZ,6T-6U
SESweden|SA-SM,7S,8S
SGSingapore|S6,9V
SHSt Helena|ZD7
SHAscension I.|ZD8
SHTristan Cunha|ZD9
SISlovenia|S5
SJSvalbard|JW
SJJan Mayen|JX
SKSlovakia|OM
SLSierra Leone|9L
SMSan Marino|T7
SNSenegal|6V-6W
SOSomalia|T5,6O
SRSuriname|PZ
SSSouth Sudan|Z8
STSao Tome|S9
SVEl Salvador|HU,YS
SXSint Maarten|PJ7
SYSyria|YK,6C
SZEswatini|3DA-3DM
TCTurks, Caicos|VP5,VQ5
TDChad|TT
TGTogo|5V
THThailand|HS,E2
TJTajikistan|EY
TLTimor-Leste|4W
TMTurkmenistan|EZ
TNTunisia|TS,3V
TOTonga|A3
TRTurkey|TA-TC,YM
TTTrinidad|9Y-9Z
TVTuvalu|T2
TWTaiwan|BM-BQ,BU-BX
TZTanzania|5H-5I
UAUkraine|EM-EO,UR-UZ
UGUganda|5X
UNUnited Nations|4U
USUnited States|K,N,W,AA-AK
USAlaska|KL,AL,NL,WL
USHawaii|KH6-KH7,AH6-AH7,NH6-NH7,WH6-WH7
UYUruguay|CV-CX
UZUzbekistan|UJ-UM
VAVatican City|HV
VCSt Vincent|J8
VEVenezuela|YV-YY,4M
VGBr. Virgin Is.|VP2V
VIUS Virgin Is.|KP2,NP2,WP2
VNVietnam|XV,3W
VUVanuatu|YJ
WFWallis, Futuna|FW
WSSamoa|5W
XKKosovo|Z6
XMOrder of Malta|1A
YEYemen|7O
YTMayotte|FH
ZASouth Africa|ZR-ZU,S8
ZMZambia|9I-9J
ZWZimbabwe|Z2
";

/// How many characters of `call` the prefix `p` ("DL", "DA-DR") covers, 0 when it doesn't fit.
fn fits(p: &[u8], call: &[u8]) -> usize {
    let (lo, hi) = match p.iter().position(|&c| c == b'-') {
        Some(i) => (&p[..i], &p[i + 1..]),
        None => (p, p),
    };
    let n = lo.len();
    if n == 0 || hi.len() != n || call.len() < n {
        return 0;
    }
    let last = call[n - 1];
    if call[..n - 1] == lo[..n - 1] && lo[n - 1] <= last && last <= hi[n - 1] { n } else { 0 }
}

/// The place whose prefix fits the most of `call`, upper case.
#[inline(never)]
fn by_prefix(call: &[u8]) -> Option<Country> {
    let mut best: (usize, Option<Country>) = (0, None);
    for line in PLACES.split_terminator('\n') {
        let Some((head, prefixes)) = line.split_once('|') else { continue };
        for p in prefixes.as_bytes().split(|&c| c == b',') {
            let n = fits(p, call);
            if n > best.0 {
                if let (Some(code), Some(name)) = (head.get(..2), head.get(2..)) {
                    best = (n, Some(Country { code, name }));
                }
            }
        }
    }
    best.1
}

/// A whole call, not a word of free text: letters and digits, a digit past the first character, a letter last.
fn is_call(c: &[u8]) -> bool {
    (3..=11).contains(&c.len())
        && c.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && c[1..].iter().any(u8::is_ascii_digit)
        && c[c.len() - 1].is_ascii_uppercase()
}

/// Where a call (upper case) was issued, or where it says it is: "EA8/DL1ABC" and "DL1ABC/EA8" are in the Canary
/// Islands, "DL1ABC/P" in Germany. None at sea ("/MM"), in the air ("/AM"), and for what isn't a known call.
pub fn of_call(call: &[u8]) -> Option<Country> {
    let mut parts = call.split(|&c| c == b'/');
    let (a, b, c) = (parts.next()?, parts.next(), parts.next());
    if parts.next().is_some() || [b, c].iter().flatten().any(|&s| s == b"MM" || s == b"AM") {
        return None;
    }
    let Some(b) = b else { return if is_call(a) { by_prefix(a) } else { None } };
    if !is_call(a) {
        // the place first: "F/IU2VTM", "F/IU2VTM/P"
        return if is_call(b) && !a.is_empty() { by_prefix(a) } else { None };
    }
    if is_call(b) && b.len() > a.len() {
        return by_prefix(a); // a place that looks like a call itself
    }
    // the place after the call; one letter, a number and the usual words aren't places
    let word = b.len() < 2 || b.iter().all(u8::is_ascii_digit) || [&b"QRP"[..], b"LH", b"LGT", b"POTA", b"SOTA"].contains(&b);
    if word { by_prefix(a) } else { by_prefix(b).or_else(|| by_prefix(a)) }
}

/// The great circle between two grid squares' centres ("JN45"): kilometres, and the bearing to start on in degrees.
/// None when one isn't a square.
pub fn path(from: &[u8; 4], to: &[u8; 4]) -> Option<(u32, f32)> {
    let centre = |g: &[u8; 4]| {
        let ok = g[..2].iter().all(|c| (b'A'..=b'R').contains(c)) && g[2..].iter().all(u8::is_ascii_digit);
        let at = |i: usize, base: u8| f32::from(g[i].wrapping_sub(base));
        ok.then(|| (at(1, b'A') * 10.0 + at(3, b'0') - 89.5, at(0, b'A') * 20.0 + at(2, b'0') * 2.0 - 179.0))
    };
    let ((lat1, lon1), (lat2, lon2)) = (centre(from)?, centre(to)?);
    let ((s1, c1), (s2, c2), (sd, cd)) = (sin_cos(rad(lat1)), sin_cos(rad(lat2)), sin_cos(rad(lon2 - lon1)));
    let (east, north) = (c2 * sd, c1 * s2 - s1 * c2 * cd);
    let arc = atan2(sqrt(east * east + north * north), s1 * s2 + c1 * c2 * cd);
    let b = deg(atan2(east, north));
    Some(((arc * 6_371.0 + 0.5) as u32, if b < 0.0 { b + 360.0 } else { b }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sat::look::point16;
    use std::collections::BTreeMap;
    use std::string::{String, ToString};
    use std::vec::Vec;

    fn name(c: &str) -> &'static str {
        of_call(c.as_bytes()).map_or("", |c| c.name)
    }

    #[test]
    fn calls_and_their_countries() {
        for (call, want) in [
            ("IU2VTM", "Italy"), ("IS0ABC", "Sardinia"), ("IZ0ABC", "Italy"), ("DL1ABC", "Germany"), ("EA4XYZ", "Spain"),
            ("EA8AB", "Canary Islands"), ("EA6AB", "Balearic Is."), ("SP1ABC", "Poland"), ("G4XYZ", "England"), ("MM0ABC", "Scotland"),
            ("2E0ABC", "England"), ("2W0ABC", "Wales"), ("K1ABC", "United States"), ("AA1AB", "United States"), ("AL7AB", "Alaska"),
            ("KL7AB", "Alaska"), ("KH6AB", "Hawaii"), ("KP4AB", "Puerto Rico"), ("JA1ABC", "Japan"), ("R3QX", "Russia"),
            ("RU3QR", "Russia"), ("RO6OP", "Russia"), ("UR5ABC", "Ukraine"), ("UN7AB", "Kazakhstan"), ("SV8LMQ", "Greece"),
            ("SV9AB", "Crete"), ("HB9ABC", "Switzerland"), ("HB0AB", "Liechtenstein"), ("9A1AB", "Croatia"), ("3D2AB", "Fiji"),
            ("3DA0AB", "Eswatini"), ("BV1AB", "Taiwan"), ("BY1AB", "China"), ("BG7NZL", "China"), ("VK9XAB", "Christmas I."), ("VK2AB", "Australia"),
            ("CT1ABC", "Portugal"), ("CT3AB", "Madeira"), ("CU2AB", "Azores"), ("OH0AB", "Aland Islands"), ("OH2AB", "Finland"),
            ("FK8AB", "New Caledonia"), ("F4XYZ", "France"), ("TK5AB", "Corsica"), ("4U1ITU", "United Nations"), ("LU1AB", "Argentina"),
        ] {
            assert_eq!(name(call), want, "{call}");
        }
    }

    #[test]
    fn a_place_before_or_after_the_call() {
        for (call, want) in [
            ("EA8/DL1ABC", "Canary Islands"), ("DL1ABC/EA8", "Canary Islands"), ("F/IU2VTM", "France"), ("F/IU2VTM/P", "France"),
            ("IU2VTM/P", "Italy"), ("IU2VTM/5", "Italy"), ("IU2VTM/QRP", "Italy"), ("K1ABC/VP9", "Bermuda"), ("VP9/K1ABC", "Bermuda"),
        ] {
            assert_eq!(name(call), want, "{call}");
        }
    }

    #[test]
    fn what_has_no_country() {
        for call in ["", "/", "Q1ABC", "DL1ABC/MM", "DL1ABC/AM", "F/IU2VTM/MM", "...", "TNX", "BOB", "5W", "73", "JN45", "RR73", "A/B/C/D"] {
            assert_eq!(name(call), "", "{call}");
        }
    }

    /// The table itself: codes, names that fit their row, ranges of one character, and no prefix twice.
    #[test]
    fn the_table_is_well_formed() {
        let mut seen = BTreeMap::<String, &str>::new();
        for line in PLACES.lines() {
            let (head, prefixes) = line.split_once('|').expect(line);
            assert!(head.is_ascii() && head[..2].bytes().all(|c| c.is_ascii_uppercase()), "{line}");
            assert!((1..=NAME_MAX).contains(&head[2..].len()), "{line}");
            for p in prefixes.split(',') {
                let (lo, hi) = p.split_once('-').unwrap_or((p, p));
                let n = lo.len();
                assert!((1..=4).contains(&n) && hi.len() == n && lo[..n - 1] == hi[..n - 1] && lo <= hi, "{line}: {p}");
                assert_eq!(p.contains('-'), lo != hi, "{line}: {p}");
                for c in lo.as_bytes()[n - 1]..=hi.as_bytes()[n - 1] {
                    let one = lo[..n - 1].to_string() + &(c as char).to_string();
                    if let Some(other) = seen.insert(one.clone(), line) {
                        panic!("{one}: {other} and {line}");
                    }
                }
            }
        }
        assert!(seen.len() > 700, "{}", seen.len());
    }

    /// Against the same great circle in f64, over the whole globe.
    #[test]
    fn the_way_there() {
        let near = |to: &[u8; 4]| path(b"JN45", to).map(|(km, b)| (km, point16(b))).unwrap();
        for (to, km, dir) in [(b"JO62", 831, "NNE"), (b"JN18", 564, "NW"), (b"IN80", 1_122, "WSW"), (b"PM95", 9_750, "NE"), (b"FN42", 6_200, "WNW")] {
            let (k, d) = near(to);
            assert!(k.abs_diff(km) <= km / 20, "{} {k} km", std::str::from_utf8(to).unwrap());
            assert_eq!(d, dir, "{}", std::str::from_utf8(to).unwrap());
        }
        assert_eq!(path(b"JN45", b"JN45").unwrap().0, 0);
        assert_eq!((path(b"JN45", b"ZZ99"), path(b"\0\0\0\0", b"JN45")), (None, None));
        let squares: Vec<[u8; 4]> = (0..18 * 18u16)
            .map(|i| [i % 18 + 65, i / 18 + 65, i % 10 + 48, i / 7 % 10 + 48].map(|c| c as u8))
            .collect();
        let pos = |g: &[u8; 4]| {
            let v = |i: usize, b: u8| f64::from(g[i] - b);
            ((v(1, b'A') * 10.0 + v(3, b'0') - 89.5).to_radians(), (v(0, b'A') * 20.0 + v(2, b'0') * 2.0 - 179.0).to_radians())
        };
        for a in squares.iter().step_by(5) {
            for b in &squares {
                let ((la, lo), (lb, lp)) = (pos(a), pos(b));
                let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * ((lp - lo) / 2.0).sin().powi(2);
                let want = 2.0 * h.min(1.0).sqrt().asin() * 6_371.0;
                let (km, bearing) = path(a, b).unwrap();
                assert!((f64::from(km) - want).abs() < 4.0, "{a:?} {b:?} {km} {want}");
                let (e, n) = ((lp - lo).sin() * lb.cos(), la.cos() * lb.sin() - la.sin() * lb.cos() * (lp - lo).cos());
                // near the square itself and the far side of the globe the bearing means nothing
                if (100.0..19_900.0).contains(&want) {
                    let off = (f64::from(bearing) - e.atan2(n).to_degrees()).rem_euclid(360.0);
                    assert!(off.min(360.0 - off) < 0.1, "{a:?} {b:?} {bearing}");
                }
            }
        }
    }
}
