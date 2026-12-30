use super::*;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const NOW: u64 = 1_900_000_000;
fn fixed_clock() -> u64 {
    NOW
}
const KEY_N: &str = "6ax_VDdguUkeEfrQyFv6QYznnEaDkGyq1peGugF3U45kiLvEa9xfLM7n5NY9G6Aw_kj8QMBVPFjd07kmquHhDcuUHGfcvovAYDOc8fd5gId97ZzNbS2-kx7miQfWKb5u0rZRZwGvvXKLjmzUzplQ3OFkUSkfcNlzFCMxMcZG-pg8_PF0xOhmgj1yaTPib-w2IncwhPT-xrjqGE8I1V5BptuMkE08UEUXNRoH0vsbGl7m7HvVHOReoDiWzDLjroV8HjZqn1v5435kNmUzf0fyuK4WricYGqqQgSDpQ2ejF9X_zyhClgCN6nphsov6npsjcq7oK5_jZrFLwV-t8ANKGQ";
const OTHER_N: &str = "uyZADv3m6Ud4K6f18gsty_5qNVzhtfIlsPz2NpeB_80OJ6ysAD00NB95jxaepvM9PRVquojL82mwo3gTPCPkdBpHRN6IV53MszwLJmfdZKKIJPkUuqBPYoBTyuhy2Jo3PDFY3YwlNypXfh0g_dVm1U_wXAV8w4BCY1hyxrCAYpPy7Yr80UjicmCZGb4i0-lAodCJ3whR8SjeMvBtYbhpvsBtyDNZrB65o6XI21wBqoAuXD-WQGpTPJg30agbVJUyzqhTTzuvUjOvnxzeGV2KS9ikgib8F3rEaYegNGWN-FTXmGlDRycsqD1c17NRqbcAHv47M5Dh0mK8WDkzKZnq7Q";
const WEAK_N: &str = "tCgmTRb91xNeudmUrMtsYJRfVmAXF0NaUHjXmt9XBENApIkWuIyqDu9g1V7Q22cIr_qBSciW7eCeitEA12Yuv-KS2bU-kwjDxan_uqdeG2cDdW3novF7LeHwvgYVXShv4x6IgkXQtvCWqTIp6T_zNvDFWRW78w_zM42G_ZylEfs";
const N_2047: &str = "Zpq7kZ0lgDTQuYDWevGSMdNtlhoIonWCYLh3ictTiG1HPHTzv_AbTIGXbSjkLqFv6Gks9Wdb8TQ1dfBwu3jlzNiLeCO1RrPWqq5OzRwR2wx8CV2_j3IBMfWzhKWEMyXrymuiaZxqgkj6kc4tKxz_iRn6ZYjfR09PZEylwO-aCQHPEb3oEtPVdOv2sIdijM0XDqOoKq3os1H7CaS5jEcoUZvzq4y4DSWLcfeCYpRN7dY1pQtQJ9qvPRJenreh7h32H10AzyrnrSvUAk7j-gRHe8G-wNJcP_WtHGccxc9rXTgSprbd_G-DhQGeCsoY8AAURr5NiB8684s1wO4DBd3QrQ";
const TOKEN_2047: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im4ifQ.Jo1eF9wNPFU2BrlGelwEorQZdVJqrDzOvcx4xGhrRX0TnCy4eLeagCK_fFN7NKc5T089HrKvXKQ1KqtpLJxuxFpSJwnsEelMy9QIQRLNb_s4lcevmEYgT9kGL5pUkH3STreCBvWbcfPCZadVoEEUI8G7Xpt55FMISj-WcvB9d7TPQR_eMWpjLom1HYsEieh58sWhNohHM7qlJfNKodOjOIVOaM52i1_EOEAlBgf3yd-DGSs2Fxtf22RCMNh0i5gGIGZEmYcFHUdSTsKi0FQnYDgJe_pHXZ5ppad9G71bD2RqlH31Qrs5eb4fD_5_01L6_WmhQMTvxPolDxzucziQuA";
const TOKEN_SIGNIN_1: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6Im9haWFwcF8xIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiZXhwIjoxOTAwMDAwNjAwLCJub25jZSI6Im5vbmNlLTEifQ.enuliByL1wcY-flVLUZ7c9xsPB735Xn19n9XJ_wC7Q2B5oCSI9ihdjJ3hcLo-sqh3HwdJHDCXphmFd2tq-UYXYFMh08j7-VxLjCFv_4DzgLVx9E1duMgv05EbM4EaqxQqsqHQt_tA2nSI_M6U5i04PbnQUWz1tjAnPnhPVNqFZO9qttd3ZKux1YqmZ0Kh53o-CMrtPef0U3Sdf8EXKgxsABh_03iv_yAoVCZS5mInYeMtel6kiJSYA16TYPbZkgG-v4pNYxoPOKIMINWpLqzHZw-q3nvQ-MzdKvOXNet161-aTb5fLMlRh-26rUl_69J39AmBl1NHmFe6ToTEiVM_Q";
const TOKEN_SIGNIN_2: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6Im9haWFwcF8xIiwic3ViIjoidXNlci0xIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiZXhwIjoxOTAwMDAwNjAwLCJub25jZSI6Im5vbmNlLTIifQ.ywCp3oET-kF3N8KWH7FRk4LalpR6eKYxV5FM7qRZUz4kY3jhtnwPYPn_CwdhTz4NovtpFaZuChikvBRyzLntM80HBtCtOSwSzeEhg-SzNQbNpf6CF9aEzyywcpl8I2vVUu4tp-PDBUPCt1tnBBkFo1uOVBQqLDThSVO8V3KOu0GnhLHcLifFJ0UzdQcWIUThTqNcPBI_5_MhQPWcNPaDXurmzstzocXwFGcF0Ic0GZPTLVHGExoK-xNzRgjI8nueSQWTw12Vue2-Tf5x_bK_QG066Un4-1_SY5l6gy9B8ZirO2WziU1hE4YxJsCkK-EalYMuGE62HC514CQ-kvGtTw";
const TOKEN_USER_2: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6Im9haWFwcF8xIiwic3ViIjoidXNlci0yIiwiZW1haWwiOiJhQGV4YW1wbGUuY29tIiwiZXhwIjoxOTAwMDAwNjAwLCJub25jZSI6Im5vbmNlLTEifQ.uum9ptQoV__474k0Qh8bPVRNTRhj0q1gbmJ9ByWxxr33jUx5tZx6MKtQn3BFWvkgXMUrCU0A85i19v8siWVT3xo8Y-9vd5oO4iJtEV0yIn84XyLPDbW_PVZaHoDtaVw4_LbX2Hnb9gxMrI0sVBk8qy2J01MqTBv_V-FyqrZOFY2rK_ym1nYwnFn2xJ10c91VjYnF2EFvK-0harJJyk3oEKZhcHMXr2koGUojd-a4XqOBMiPJgXu_0GRk5lMyKQo1AWUhBi98i79UCfzWggOvDCeaT3T02rpR-ECuTaLhibBN9OD6wAMBcs4AK2MK0Pi87UsrO7Cgo8NtHwBbTVWz5A";
const TOKEN_VERIFY: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im4ifQ.B5jeX6wmoOS7vuS1Nah4OJSDMmWfB3ATwY-v9HE-tgs8C2t3qH3EM13iyC05wRhzRncDAfc63Hs4rrBml3Ozp05OhwX0SaTStAG1aH6bvLEz19nclxL7lrMPxnK3ANk07MHMgdI-hy_r20SrHE5TcriQ7-ov7b38i8NGB_IM8mw-99cbwuFgMaiu1LkBwXxM5kADQmtCOwweMvQUqB5vNWun4X7e-2yoxzwsFiodiPUlGoSLFQ77aA4JYolwGMBuYW-5kJhBDEoG-E195EjzfUfHbaoYtsg2w9G2uCS0AZwjNkyA74ypXYfabUC5vhZ3SGe_7DIx__bbNuFkmWnRvw";
const TOKEN_BAD_ISSUER: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2V2aWwuZXhhbXBsZSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im4ifQ.uQk-3T_n6r842mYf0quAmfjcww1F_QqHjuLO6uK8z-HBzUyE_be0Ss_ixOwgL2CJ4q-iomaykHnxN5b5GxIPhhS2qlEQi3yowOzdodTcpLX2HixBdbmN4dHpTdy3NNmyT_wnh7pfeZuvIU59iaSiES507NYrti1n56ZZe1PyevTXhoTj4gZWr3UuYLX8nL7VatXpskj7_rTFS7gBM7Ng5fHPiWc58yDe24mSAspQCkMw0sD2XbYZ7Exho81ZsBtJylIiMPotgqSZKnpTHtP5p-bSIvdRQQ9kXtqmBVDETe9rzLmw4Z7UV3feHylrXWOx3H6HSBBnuVapSMe-OXZ3CA";
const TOKEN_BAD_AUD: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6Im9haWFwcF85Iiwic3ViIjoicyIsImV4cCI6MjAwMDAwMDAwMCwibm9uY2UiOiJuIn0.2sxnRZTa_CU2T8_nRswejnSssy8h7XDv3W0EUiLydWbRk4bkt6HzlCluyH30MjcSwGnpu84cMq4rG33fvT3GuJ7LwklpkqUkqI0-GIW886Ps4j6_ggC7FpbyohlFBlvbcPagglvaZbq2St2GVUfrTI7IO7KlUts0no7m9j5sz-JLsUUI9tc8NCsakfhZU19aunwDWyRd2lr91o1sXWW6l0RZXOsJQpVm_RBGXHeyfdzhUDo6udWHvzuy0H0RcuynHeAdMhasY9rR2vnZk2VX_eof2zhyXQdar6cSBeEktPO2A-H71W5VOTKdCH-HrhfeWJSE5RePlIdXS8_6T4rvXw";
const TOKEN_BAD_AUD_LIST: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6WyJjIiwiZCJdLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im4ifQ.zOgRDqBnaEb6RaBeM7HB4OXhhlmZS3awM7mikvxj2hYCy_yPrF8n1TS5v5m2XG_CKnJr-yo4dGdNCs_OKO2Q1wxT6ehvSkYW8nRu-xyV7RFWesNyu39muCqRsfU9AMmzbRnFYdMc8azI5ipji4vj3nxtySJDax650XwWz-DnCtJOeu5cWcWGuOzPe5ArugjOpe0TALn5WnKoxCFdoN-A_5AxNNE28CB0UtalixMZSAI4Cf5uF69hXpYbQSNleJ1MVRxfBiuCJjfCuEenYvMcO_SLGzn9p5lNYA4HlWtzGSk7fy4jUNGmTSaaIJK0KyXQb1e1mMuJBAECpLP72lO_Gw";
const TOKEN_BAD_EXP: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoxLCJub25jZSI6Im4ifQ.LoDBhK7yzS32PAjUUyOEam5YN3FSqkCJQYth76bCCKfzhcRsSN-st5E9jAXJtVuCEVvbj-oHqHnhsLHUd0wJFiMByU64OXFyOZSt1Cz-KxfV0QIYur5eXtTKpuv2iQhjeqP3wwQNWe1zbbtbA3O9YrNrK5oQ51H9GNgYTMfocORB9ADQ0x4PvmyydfGAvasgzhXIx-nyIsYT-gSfJIS3xqZncA2Gh7kMfcfcfZsQxUnWVsCUUwX2NTm4ghcFKiAuZcxYnKersPDxh_-wWZITWtQmiAdMtlOE8kUsQefxVgw-FP47uy8C1s8c-AW2n_4xN7Ztd5tXc-9ar6wRhcLTdw";
const TOKEN_BAD_EXP_NONE: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjpudWxsLCJub25jZSI6Im4ifQ.0zA0UwOHOBwJ2brJu_hY8t2JTKdlr4C7u1LYTQlBzhpzeR3XtTRiBc2hch3MLr_xnvu-IlyMUlgo94Um1XOCfBWTyJ4r0POBQ9HwkzJgV1zVQYHNoYBuXkTG5KtOXJ-B25NK8e6y8RvEA3avXZCeiyzSYr3pSlPHP-BOG2P0qdU-TCGtmYBN49HHU9_0UMoCB4GgGqAhc5901E9I_HyNf4lGCpvQNEIz8XgqxLonMjA7P98ZpG5HwC8-tkNVMUgQAIZediRbZ9Nwo3bvr70vlUMveb5icb2hW5kRfPwRyjKnl-sIvCwU43-NsFR8T2w6NYjQuJ_MG9EQDyrqlY_Wew";
const TOKEN_BAD_EXP_BOOL: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjp0cnVlLCJub25jZSI6Im4ifQ.5IPYpx9TANjft3y_MUJg0-tyZvd5T-0fUTgxXt0g4Y7hGjOkwujG9THbt4uQm7p4jXokBJXaj3gCSOe6VROoGHVqu8UitoD-r33KwnAdLGq1R0flJMjapAmlK-kNyu4UIkNWsqDN-3G4cNkzz6SvOImHcwMrfPhTQmqMvHXgm7TIT8tJjYEy-IIJ0CuY2cbljqvMu5Z-PZOCpoI1m5dfUBqPXZl_o--p8SVqgizOm8MQjooxrrC5Vze60zZIqF6zYvW5oNLDsBC4GvU9Y2wnXIueVnPn7_uC5QHGK0joh9aGlmyxrYfyP4-1Hx5VUaUKED_H4fXyx3I66uD5orH2yQ";
const TOKEN_BAD_NONCE: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im9sZCJ9.kmMnaieaCSSU_GYm_LXsUtA6AgwXdCAZrnMDwYEaVpnL_oltPFuUYNw6Eqv9VH_3cQ-pFm8YWnR_bj3Pvbmojneufz-rc7iomt3ettPtMNbTTIXsMPMolCNBPqGxKhZAsEqWle3uaicFI12OHsGzBFWVZVkUv4eSQuup5y0ZGeXuEI9h041nSYTwM44Gf9rCxUb3CVB2W_N0lZQpBvl91OhcsmdH4j6RFrc6-B6uxbJzrFSiwNtCxSTCat6YiSnHPR27F6YzQYWs-z6Bl8s7QKCxJTGlgETjJbA36FLRy8KyxXNbHj-SQfSi11YOWOiRENwDD1f-qvG69n_pyaaIQA";
const TOKEN_BAD_NONCE_NULL: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6bnVsbH0.U2syrOe1hWF4LEQwxdTXpM3hc2StHebv3ttuaNpZphT21jnXzZQP5aTre8QbEUMZPWivO3avsBS9WJMvVBYdRZfmtLDHP6_25XXr1R6-gJarqIkvk-U2jHCVth-yBmSbGo_xIyigc2eisNIA3ILXSUtPlR4-4wBqWYtZn81R-fcvdoBFk2E2BiF1xH-t_170vaA0F1sS4lyPDGQC3kapLBuKhtfiI-w6Q1Yh9mXu_dWKC4MCe4ssPCkES2SUq8N65yDn2PKgpW79N3iWXjl3d8ZqvbRr03HK7mqI6eV7blv0xeEwzgY0J2coz6fLewf0CJuKUoSx8SP8VOsHKH8yNA";
const TOKEN_BAD_SUB: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiIiLCJleHAiOjIwMDAwMDAwMDAsIm5vbmNlIjoibiJ9.Gf0E3idb0ZLHdoKEZEpuW4UEwCLeVRWtA8w3xrTJ6y8rV2NgICuxTkbbTPUHo24Brg8jtVoq5oK7stYJTVqr5rS6JdnRFsBC-JsOuiuSP9_sJmbZZ6rsGEqd4Bh8UX4W8gsi9CwRnDv5lwOnYshSE6eT5OZ6X2yZ5kJCR2tiiQWHlZdCpq4j7zwe9E3f4K-ydWu4WKAWS9CcHnSI_xyYRb1irFXPTttVBsnKbllBo09n3ZvNa8QCxD0jRKhSA4O49iqFsN5zA7WwZVqR36NkDu2uahG4UDRkhIX8AaLPCgCbvCLdQLylZZcjAgbkQFeW85SDq25PPgFSm0S7T8LGEg";
const TOKEN_WEAK: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImMiLCJzdWIiOiJzIiwiZXhwIjoyMDAwMDAwMDAwLCJub25jZSI6Im4ifQ.GiOrpVTJeLZqru0fDNBXaEhcOMg8NuVuWPuyAqMh7HLAjXzNqYnpc7JQF2jfAoNbKHHWf-UAeI9L8SGZaf2ML43xRpm51N0jH5eWCFdJKqp3BpvDgzbCFXCQMh7Ge5GvFS8HLZXVrQ-BGlvwkTlbb8hpGO03IDhE6jkq48ILWg4";

type TokenClock = Arc<Mutex<Option<(Arc<AtomicU64>, u64)>>>;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Self {
        for _ in 0..100 {
            let path = std::env::temp_dir().join(format!(
                "skein-auth-{tag}-{}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("create test directory: {error}"),
            }
        }
        panic!("could not create a unique test directory");
    }
    fn file(&self) -> String {
        self.0
            .join("config/chatgpt.json")
            .to_str()
            .unwrap()
            .to_string()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn keys(n: &str) -> Value {
    json!({"keys": [{"kty": "RSA", "kid": "k1", "n": n, "e": "AQAB"}]})
}

fn reply(token: &str) -> Value {
    json!({
        "access_token": "access-1",
        "refresh_token": "refresh-1",
        "expires_in": 3600,
        "scope": SCOPES,
        "id_token": token,
    })
}

struct MockOpenAI {
    token_url: String,
    jwks_url: String,
    forms: Arc<Mutex<Vec<String>>>,
    answer: Arc<Mutex<(u16, String)>>,
    token_clock: TokenClock,
}

impl MockOpenAI {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let forms = Arc::new(Mutex::new(Vec::new()));
        let answer = Arc::new(Mutex::new((200, reply(TOKEN_SIGNIN_1).to_string())));
        let token_clock = Arc::new(Mutex::new(None));
        let server_forms = Arc::clone(&forms);
        let server_answer = Arc::clone(&answer);
        let server_clock = Arc::clone(&token_clock);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let server_forms = Arc::clone(&server_forms);
                let server_answer = Arc::clone(&server_answer);
                let server_clock = Arc::clone(&server_clock);
                thread::spawn(move || {
                    handle_openai(stream, &server_forms, &server_answer, &server_clock)
                });
            }
        });
        Self {
            token_url: format!("http://127.0.0.1:{port}/token"),
            jwks_url: format!("http://127.0.0.1:{port}/keys"),
            forms,
            answer,
            token_clock,
        }
    }

    fn advance_clock_on_token(&self, clock: Arc<AtomicU64>, to: u64) {
        *self.token_clock.lock().unwrap() = Some((clock, to));
    }

    fn set_reply(&self, value: Value) {
        *self.answer.lock().unwrap() = (200, value.to_string());
    }

    fn set_status(&self, status: u16, body: &str) {
        *self.answer.lock().unwrap() = (status, body.to_string());
    }

    fn forms(&self) -> Vec<String> {
        self.forms.lock().unwrap().clone()
    }
}

fn handle_openai(
    mut stream: TcpStream,
    forms: &Mutex<Vec<String>>,
    answer: &Mutex<(u16, String)>,
    token_clock: &TokenClock,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let Ok(count) = stream.read(&mut chunk) else {
            return;
        };
        if count == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..count]);
        if let Some(position) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..position]);
            let length = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse().ok())
                })
                .unwrap_or(0);
            if raw.len() >= position + 4 + length {
                break;
            }
        }
    }
    let head_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(raw.len());
    let head = String::from_utf8_lossy(&raw[..head_end]);
    let first = head.lines().next().unwrap_or("");
    let mut fields = first.split_whitespace();
    let method = fields.next().unwrap_or("");
    let path = fields.next().unwrap_or("");
    let body = raw
        .get(head_end.saturating_add(4)..)
        .map(String::from_utf8_lossy)
        .unwrap_or_default()
        .to_string();
    let (status, response) = if method == "GET" && path == "/keys" {
        (200, keys(KEY_N).to_string())
    } else if method == "POST" && path == "/token" {
        forms.lock().unwrap().push(body);
        if let Some((clock, to)) = token_clock.lock().unwrap().clone() {
            clock.store(to, Ordering::SeqCst);
        }
        answer.lock().unwrap().clone()
    } else {
        (404, "{}".to_string())
    };
    let response = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        response.len(),
        response
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn endpoints(openai: &MockOpenAI) -> Endpoints<'_> {
    Endpoints {
        authorize: AUTHORIZE,
        token: &openai.token_url,
        jwks: &openai.jwks_url,
    }
}

fn secrets(n: &str) -> Secrets {
    Secrets {
        state: format!("state-{n}"),
        nonce: format!("nonce-{n}"),
        verifier: format!("verifier-{n}"),
        host_id: "urn:uuid:00000000-0000-4000-8000-000000000001".into(),
    }
}

fn ask_from(address: &str) -> HashMap<String, String> {
    parse_query(address.split_once('?').unwrap().1).unwrap()
}

fn form_fields(form: &str) -> HashMap<String, String> {
    parse_query(form).unwrap()
}

fn callback(address: &str, extra: &[(&str, &str)]) -> u16 {
    let ask = ask_from(address);
    let redirect = ask["redirect_uri"].clone();
    let mut fields = vec![("state", ask["state"].as_str())];
    fields.extend_from_slice(extra);
    let query = form_encode(&fields);
    let rest = redirect.strip_prefix("http://").unwrap();
    let (authority, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(authority).unwrap();
    let request =
        format!("GET /{path}?{query} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0)
}

fn sign_in_once(
    path: &str,
    openai: &MockOpenAI,
    secrets: &Secrets,
    extra: &[(&str, &str)],
) -> Result<Map<String, Value>, String> {
    let endpoints = endpoints(openai);
    sign_in_with(
        path,
        secrets,
        |address| {
            assert_eq!(callback(address, extra), 200);
        },
        fixed_clock,
        Duration::from_secs(5),
        &endpoints,
    )
}

fn saved(path: &str) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

fn assert_refused(
    path: &str,
    openai: &MockOpenAI,
    secrets: &Secrets,
    extra: &[(&str, &str)],
    why: &str,
) {
    let error = sign_in_once(path, openai, secrets, extra).unwrap_err();
    assert!(error.contains(why), "{error}");
    for secret in ["access-1", "refresh-1", "code-1"] {
        assert!(!error.contains(secret), "{error}");
    }
    assert!(saved(path).get("access_token").is_none());
}

#[test]
fn base64url_round_trip_is_canonical() {
    for raw in [
        b"".as_slice(),
        b"f",
        b"fo",
        b"foo",
        b"foob",
        b"fooba",
        b"foobar",
    ] {
        let encoded = b64url(raw);
        assert_eq!(b64url_decode(&encoded).unwrap(), raw);
        assert!(b64url_decode(&format!("{encoded}=")).is_err());
    }
    assert!(b64url_decode("a").is_err());
    assert!(b64url_decode("YQ").is_ok());
    assert!(b64url_decode("abc").is_ok());
}

#[test]
fn first_sign_in_registers_and_saves_the_token_file() {
    let dir = Dir::new("first");
    let openai = MockOpenAI::new();
    let secrets = secrets("1");
    let path = dir.file();
    let mut asked = String::new();
    let endpoints = endpoints(&openai);
    let record = sign_in_with(
        &path,
        &secrets,
        |address| {
            asked = address.to_string();
            let ask = ask_from(address);
            let redirect = ask["redirect_uri"].clone();
            let wrong = redirect.replace("/auth/", "/other/");
            let mut stream = TcpStream::connect(
                wrong
                    .strip_prefix("http://")
                    .unwrap()
                    .split('/')
                    .next()
                    .unwrap(),
            )
            .unwrap();
            let request = format!(
                "GET {}?state={}&code=code-1&client_id=oaiapp_1 HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
                wrong.strip_prefix("http://")
                    .unwrap()
                    .split_once('/')
                    .map(|(_, p)| format!("/{p}"))
                    .unwrap(),
                ask["state"]
            );
            stream.write_all(request.as_bytes()).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 404"), "{response}");
            assert_eq!(callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]), 200);
        },
        fixed_clock,
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap();
    let ask = ask_from(&asked);
    assert_eq!(ask["client_id"], "dynamic_agent_client");
    assert_eq!(ask["agent_name_hint"], "Skein");
    assert!(ask["redirect_uri"].starts_with("http://127.0.0.1:"));
    assert!(ask["redirect_uri"].ends_with("/auth/callback"));
    assert_eq!(ask["state"], secrets.state);
    assert_eq!(ask["nonce"], secrets.nonce);
    assert_eq!(ask["scope"], SCOPES);
    assert_eq!(ask["resource"], RESOURCE);
    assert_eq!(ask["code_challenge_method"], "S256");
    assert_eq!(
        ask["code_challenge"],
        b64url(&sha256(secrets.verifier.as_bytes()))
    );
    let form = form_fields(&openai.forms()[0]);
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["code"], "code-1");
    assert_eq!(form["client_id"], "oaiapp_1");
    assert_eq!(form["code_verifier"], secrets.verifier);
    assert_eq!(form["redirect_uri"], ask["redirect_uri"]);
    assert_eq!(form["resource"], RESOURCE);
    let value = saved(&path);
    assert_eq!(value["access_token"], "access-1");
    assert_eq!(value["refresh_token"], "refresh-1");
    assert_eq!(value["client_id"], "oaiapp_1");
    assert_eq!(value["subject"], "user-1");
    assert_eq!(value["expires_at"], NOW + 3600);
    assert!(value.get("id_token").is_none());
    assert_eq!(record["client_id"], "oaiapp_1");
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn repeated_sign_in_keeps_registration_and_clears_renewal_marker() {
    let dir = Dir::new("repeat");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let mut first_asked = String::new();
    let first_endpoints = endpoints(&openai);
    sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            first_asked = address.to_string();
            assert_eq!(
                callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]),
                200
            );
        },
        fixed_clock,
        Duration::from_secs(5),
        &first_endpoints,
    )
    .unwrap();
    let first = saved(&path);
    let mut changed = first.clone();
    changed["renewal_started"] = json!(1);
    fs::write(&path, changed.to_string()).unwrap();
    openai.set_reply(reply(TOKEN_SIGNIN_2));
    let mut asked = String::new();
    let endpoints = endpoints(&openai);
    sign_in_with(
        &path,
        &secrets("2"),
        |address| {
            asked = address.to_string();
            assert_eq!(callback(address, &[("code", "code-1")]), 200);
        },
        fixed_clock,
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap();
    let ask = ask_from(&asked);
    assert_eq!(ask["client_id"], "oaiapp_1");
    assert!(!ask.contains_key("agent_name_hint"));
    assert!(!ask.contains_key("id_token_hint"));
    assert_eq!(ask["nonce"], "nonce-2");
    assert_ne!(ask["state"], "state-1");
    let after = saved(&path);
    assert_eq!(after["client_id"], "oaiapp_1");
    assert_eq!(after["ext_agent_host_id"], first["ext_agent_host_id"]);
    assert!(after.get("renewal_started").is_none());
    assert_ne!(
        ask["code_challenge"],
        ask_from(&first_asked)["code_challenge"]
    );
    assert_ne!(ask["state"], ask_from(&first_asked)["state"]);
}

#[test]
fn failed_first_sign_in_can_be_retried_with_the_same_host() {
    let dir = Dir::new("retry");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let error =
        sign_in_once(&path, &openai, &secrets("1"), &[("error", "access_denied")]).unwrap_err();
    assert!(error.contains("access_denied"), "{error}");
    let host = saved(&path)["ext_agent_host_id"].clone();
    assert!(host.is_string(), "{host}");
    assert!(saved(&path).get("access_token").is_none());
    let second = sign_in_once(
        &path,
        &openai,
        &secrets("1"),
        &[("code", "code-1"), ("client_id", "oaiapp_1")],
    )
    .unwrap();
    assert_eq!(second["ext_agent_host_id"], host);
    assert_eq!(saved(&path)["access_token"], "access-1");
}

#[test]
fn another_account_or_registration_cannot_replace_saved_one() {
    let dir = Dir::new("other");
    let openai = MockOpenAI::new();
    let path = dir.file();
    sign_in_once(
        &path,
        &openai,
        &secrets("1"),
        &[("code", "code-1"), ("client_id", "oaiapp_1")],
    )
    .unwrap();
    let before = saved(&path);
    openai.set_reply(reply(TOKEN_USER_2));
    let error = sign_in_once(
        &path,
        &openai,
        &secrets("1"),
        &[("code", "code-1"), ("client_id", "oaiapp_1")],
    )
    .unwrap_err();
    assert!(error.contains("different ChatGPT account"), "{error}");
    assert_eq!(saved(&path), before);
    openai.set_reply(reply(TOKEN_SIGNIN_1));
    let error = sign_in_once(
        &path,
        &openai,
        &secrets("1"),
        &[("code", "code-1"), ("client_id", "oaiapp_2")],
    )
    .unwrap_err();
    assert!(error.contains("different registration"), "{error}");
    assert_eq!(saved(&path), before);
}

#[test]
fn redirect_without_expected_state_is_rejected() {
    let dir = Dir::new("state");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let endpoints = endpoints(&openai);
    let error = sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            assert_eq!(
                callback(address, &[("state", "guess"), ("code", "code-1")]),
                404
            );
        },
        fixed_clock,
        Duration::from_millis(200),
        &endpoints,
    )
    .unwrap_err();
    assert!(error.contains("timed out"), "{error}");
    assert!(openai.forms().is_empty());
}

#[test]
fn idle_and_slow_connections_do_not_block_answer_or_timeout() {
    let dir = Dir::new("idle");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let endpoints = endpoints(&openai);
    let mut busy = Vec::new();
    let stop = Arc::new(AtomicBool::new(false));
    let began = Instant::now();
    sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            let ask = ask_from(address);
            let port = ask["redirect_uri"]
                .split(':')
                .nth(2)
                .unwrap()
                .split('/')
                .next()
                .unwrap()
                .parse::<u16>()
                .unwrap();
            for _ in 0..3 {
                busy.push(TcpStream::connect(("127.0.0.1", port)).unwrap());
            }
            let mut drip = busy[0].try_clone().unwrap();
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    if drip.write_all(b"G").is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            });
            assert_eq!(
                callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]),
                200
            );
        },
        fixed_clock,
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap();
    assert!(began.elapsed() < Duration::from_secs(3));
    stop.store(true, Ordering::SeqCst);
    drop(busy);
    let began = Instant::now();
    let error = sign_in_with(
        &dir.file(),
        &secrets("1"),
        |_address| {},
        fixed_clock,
        Duration::from_millis(200),
        &endpoints,
    )
    .unwrap_err();
    assert!(error.contains("timed out"));
    assert!(began.elapsed() < Duration::from_secs(2));
}

#[test]
fn repeated_callback_parameter_is_rejected() {
    let dir = Dir::new("duplicate");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let endpoints = endpoints(&openai);
    sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            let ask = ask_from(address);
            let redirect = ask["redirect_uri"].clone();
            let rest = redirect.strip_prefix("http://").unwrap();
            let (authority, path) = rest.split_once('/').unwrap();
            let mut stream = TcpStream::connect(authority).unwrap();
            let request = format!(
                "GET /{path}?state={}&state=&code=evil HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n",
                ask["state"]
            );
            stream.write_all(request.as_bytes()).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 404"), "{response}");
            assert_eq!(callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]), 200);
        },
        fixed_clock,
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap();
    let forms = openai.forms();
    assert_eq!(forms.len(), 1);
    assert!(forms[0].contains("code=code-1"), "{}", forms[0]);
}

#[test]
fn declined_sign_in_exchanges_no_code() {
    let dir = Dir::new("declined");
    let openai = MockOpenAI::new();
    let path = dir.file();
    assert_refused(
        &path,
        &openai,
        &secrets("1"),
        &[("error", "access_denied")],
        "access_denied",
    );
    assert!(openai.forms().is_empty());
}

#[test]
fn incomplete_registration_is_refused() {
    for issued in [None, Some("dynamic_agent_client")] {
        let dir = Dir::new("registration");
        let openai = MockOpenAI::new();
        let path = dir.file();
        let extra: Vec<(&str, &str)> = match issued {
            Some(value) => vec![("code", "code-1"), ("client_id", value)],
            None => vec![("code", "code-1")],
        };
        assert_refused(
            &path,
            &openai,
            &secrets("1"),
            &extra,
            "did not issue a client id",
        );
        assert!(openai.forms().is_empty());
    }
}

#[test]
fn subscription_scope_and_tokens_are_required() {
    for (change, why) in [
        (json!({"scope": "openid email"}), "without permission"),
        (json!({"refresh_token": null}), "no usable tokens"),
        (json!({"access_token": ""}), "no usable tokens"),
        (json!({"expires_in": "3600"}), "no usable tokens"),
        (json!({"expires_in": true}), "no usable tokens"),
    ] {
        let dir = Dir::new("tokens");
        let openai = MockOpenAI::new();
        let path = dir.file();
        let mut value = reply(TOKEN_SIGNIN_1);
        for (key, replacement) in change.as_object().unwrap() {
            value[key] = replacement.clone();
        }
        openai.set_reply(value);
        assert_refused(
            &path,
            &openai,
            &secrets("1"),
            &[("code", "code-1"), ("client_id", "oaiapp_1")],
            why,
        );
    }
}

#[test]
fn token_endpoint_errors_and_redirects_are_refused() {
    for status in [400, 302, 500] {
        let dir = Dir::new("status");
        let openai = MockOpenAI::new();
        openai.set_status(status, r#"{"error":"invalid_grant"}"#);
        let path = dir.file();
        assert_refused(
            &path,
            &openai,
            &secrets("1"),
            &[("code", "code-1"), ("client_id", "oaiapp_1")],
            &format!("{status} (invalid_grant)"),
        );
    }
}

#[test]
fn expiry_starts_after_the_browser_and_token_wait() {
    let dir = Dir::new("clock-start");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let clock = Arc::new(AtomicU64::new(NOW));
    openai.advance_clock_on_token(Arc::clone(&clock), NOW + 150);
    let browser_clock = Arc::clone(&clock);
    let read_clock = Arc::clone(&clock);
    let endpoints = endpoints(&openai);
    sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            browser_clock.store(NOW + 100, Ordering::SeqCst);
            assert_eq!(
                callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]),
                200
            );
        },
        move || read_clock.load(Ordering::SeqCst),
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap();
    assert_eq!(saved(&path)["expires_at"], NOW + 150 + 3600);
}

#[test]
fn identity_expiry_is_checked_at_verification_time() {
    let dir = Dir::new("clock-verify");
    let openai = MockOpenAI::new();
    let path = dir.file();
    let calls = AtomicUsize::new(0);
    let clock = || {
        if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            NOW
        } else {
            NOW + 700
        }
    };
    let endpoints = endpoints(&openai);
    let error = sign_in_with(
        &path,
        &secrets("1"),
        |address| {
            assert_eq!(
                callback(address, &[("code", "code-1"), ("client_id", "oaiapp_1")]),
                200
            );
        },
        clock,
        Duration::from_secs(5),
        &endpoints,
    )
    .unwrap_err();
    assert!(error.contains("expiry"), "{error}");
    assert!(saved(&path).get("access_token").is_none());
}

#[test]
fn wrong_identity_is_refused() {
    for (token, why) in [
        (TOKEN_BAD_ISSUER, "issuer"),
        (TOKEN_BAD_AUD, "audience"),
        (TOKEN_BAD_AUD_LIST, "audience"),
        (TOKEN_BAD_EXP, "expiry"),
        (TOKEN_BAD_EXP_NONE, "expiry"),
        (TOKEN_BAD_EXP_BOOL, "expiry"),
        (TOKEN_BAD_NONCE, "nonce"),
        (TOKEN_BAD_NONCE_NULL, "nonce"),
        (TOKEN_BAD_SUB, "subject"),
    ] {
        let error = verified_identity(Some(token), &keys(KEY_N), "c", "n", NOW).unwrap_err();
        assert!(error.contains(why), "{token}: {error}");
    }
}

#[test]
fn only_a_valid_rs256_signature_is_accepted() {
    let valid = TOKEN_VERIFY;
    let (head, body, signature) = {
        let parts: Vec<&str> = valid.split('.').collect();
        (parts[0], parts[1], parts[2])
    };
    let changed = b64url(
        br#"{"iss":"https://auth.openai.com","aud":"c","sub":"x","exp":2000000000,"nonce":"n"}"#,
    );
    let flipped = {
        let mut bytes = b64url_decode(signature).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        b64url(&bytes)
    };
    let none = b64url(br#"{"alg":"none","kid":"k1"}"#);
    let hs = b64url(br#"{"alg":"HS256","kid":"k1"}"#);
    let unknown = b64url(br#"{"alg":"RS256","kid":"k2"}"#);
    let no_kid = b64url(br#"{"alg":"RS256"}"#);
    let list = b64url(b"[]");
    let null = b64url(b"null");
    let string = b64url(br#""sub""#);
    let nested = b64url("[".repeat(200_000).as_bytes());
    let longer = {
        let mut bytes = b64url_decode(signature).unwrap();
        bytes.push(0);
        b64url(&bytes)
    };
    let cases = [
        ("changed claims", format!("{head}.{changed}.{signature}")),
        ("changed signature", format!("{head}.{body}.{flipped}")),
        ("no signature", format!("{head}.{body}.")),
        ("alg none", format!("{none}.{body}.{signature}")),
        ("HS256", format!("{hs}.{body}.{signature}")),
        ("unknown key", format!("{unknown}.{body}.{signature}")),
        ("no kid", format!("{no_kid}.{body}.{signature}")),
        ("two parts", format!("{head}.{body}")),
        ("empty", String::new()),
        ("padding", format!("{valid}==")),
        ("stray character", format!("{valid}!")),
        ("new line", format!("{valid}\n")),
        ("a list", format!("{head}.{list}.{signature}")),
        ("null", format!("{head}.{null}.{signature}")),
        ("a string", format!("{head}.{string}.{signature}")),
        ("deeply nested", format!("{head}.{nested}.{signature}")),
        ("not reduced", format!("{head}.{body}.{longer}")),
    ];
    for (name, token) in cases {
        let error = verified_identity(Some(&token), &keys(KEY_N), "c", "n", NOW).unwrap_err();
        assert!(error.contains("signature"), "{name}: {error}");
    }
    assert!(verified_identity(None, &keys(KEY_N), "c", "n", NOW).is_err());
    assert_eq!(
        verified_identity(Some(valid), &keys(KEY_N), "c", "n", NOW).unwrap()["sub"],
        "s"
    );
}

#[test]
fn weak_or_ambiguous_key_is_refused() {
    let weak = verified_identity(Some(TOKEN_WEAK), &keys(WEAK_N), "c", "n", NOW).unwrap_err();
    assert!(weak.contains("signature"), "{weak}");
    let below_boundary =
        verified_identity(Some(TOKEN_2047), &keys(N_2047), "c", "n", NOW).unwrap_err();
    assert!(below_boundary.contains("signature"), "{below_boundary}");
    assert_eq!(modulus_bits(&[0x7f; 256]), 2047);
    assert_eq!(modulus_bits(&[0x80; 256]), 2048);
    assert!(verified_identity(Some(TOKEN_VERIFY), &keys(KEY_N), "c", "n", NOW).is_ok());
    let ambiguous = verified_identity(
        Some(TOKEN_VERIFY),
        &json!({"keys": [
            {"kty": "RSA", "kid": "k1", "n": KEY_N, "e": "AQAB"},
            {"kty": "RSA", "kid": "k1", "n": OTHER_N, "e": "AQAB"}
        ]}),
        "c",
        "n",
        NOW,
    )
    .unwrap_err();
    assert!(ambiguous.contains("signature"), "{ambiguous}");
}

#[test]
fn compatibility_fixture_is_loaded_and_saved_privately() {
    let dir = Dir::new("fixture");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chatgpt-token.json");
    let path = dir.0.join("chatgpt.json");
    fs::write(&path, fs::read(&fixture).unwrap()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let record = chatgpt_auth::load(path.to_str().unwrap()).unwrap();
    assert_eq!(record["client_id"], "oaiapp_fixture");
    let _held = lock(path.to_str().unwrap()).unwrap();
    chatgpt_auth::save(path.to_str().unwrap(), &record).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
