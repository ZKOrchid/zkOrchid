//! Prepare shielded testnet requests and check receipts with a synchronized wallet.
use zcash_client_backend::{
    data_api::{
        InputSource, WalletCommitmentTrees, WalletRead, WalletWrite,
        wallet::{create_pczt_from_proposal, propose_standard_transfer_to_address},
    },
    fees::StandardFeeRule,
    util::SystemClock,
    wallet::OvkPolicy,
};
use zcash_primitives::transaction::builder::BundlePadding;
use zcash_protocol::{ShieldedPool, consensus::TEST_NETWORK};

/// The caller owns the wallet, randomness, user approval, signing and broadcast.
/// Never expose the returned PCZT as a public receipt. It carries wallet information.
pub fn prepare_testnet<Db>(
    db: &mut Db,
    account: <Db as WalletRead>::AccountId,
    rng: &mut impl rand_core::CryptoRng,
    source: &str,
    recipient: &str,
) -> Result<Vec<u8>, &'static str>
where
    Db: WalletWrite
        + WalletCommitmentTrees
        + InputSource<Error = <Db as WalletRead>::Error, AccountId = <Db as WalletRead>::AccountId>,
    <Db as WalletRead>::AccountId: serde::Serialize + Copy,
    <Db as InputSource>::NoteRef: Copy + Eq + Ord,
{
    let (address, amount) = zkorchid::testnet_payment(source, recipient)?;
    let proposal = propose_standard_transfer_to_address::<_, _, ()>(
        db,
        &TEST_NETWORK,
        StandardFeeRule::Zip317,
        account,
        Default::default(),
        &address,
        amount,
        None,
        None,
        ShieldedPool::Orchard,
        Default::default(),
        None,
        None,
    )
    .map_err(
        |_| "Cannot propose transfer. Check wallet sync, available shielded notes and fees.",
    )?;
    let pczt = create_pczt_from_proposal::<_, _, (), _, (), _>(
        db,
        &TEST_NETWORK,
        &SystemClock,
        rng,
        account,
        OvkPolicy::Sender,
        &proposal,
        None,
        BundlePadding::DEFAULT,
    )
    .map_err(|_| "Wallet could not assemble this proposal into a PCZT.")?;
    pczt.serialize().map_err(|_| "PCZT serialization failed.")
}

/// Require a single exact incoming output on the intended account, at or after invoice creation.
/// The caller supplies a synchronized testnet wallet and must consume each transaction only once.
pub fn check_testnet_receipt<Db: WalletRead>(
    db: &Db,
    account: Db::AccountId,
    txid: zcash_protocol::TxId,
    source: &str,
    recipient: &str,
    earliest: zcash_protocol::consensus::BlockHeight,
    confirmations: std::num::NonZeroU32,
) -> Result<u32, &'static str> {
    use zcash_client_backend::{TransferType, data_api::Account, decrypt_transaction};
    use zcash_keys::address::Address;
    let (address, amount) = zkorchid::testnet_payment(source, recipient)?;
    let height = db
        .get_tx_height(txid)
        .map_err(|_| "Could not read mined height.")?
        .ok_or("Payment is not mined in this wallet.")?;
    if height < earliest {
        return Err("Transaction predates this invoice.");
    }
    let scanned = db
        .block_fully_scanned()
        .map_err(|_| "Cannot read wallet scan progress.")?
        .ok_or("Scan the wallet first.")?
        .block_height();
    let tip = db
        .chain_height()
        .map_err(|_| "Cannot read wallet tip.")?
        .ok_or("Unknown wallet tip.")?;
    if scanned != tip || height > tip {
        return Err("Finish syncing the wallet.");
    }
    let depth = u32::from(tip) - u32::from(height) + 1;
    if depth < confirmations.get() {
        return Err("Waiting for more confirmations.");
    }
    let tx = db
        .get_transaction(txid)
        .map_err(|_| "Cannot read transaction.")?
        .ok_or("Download the full transaction into the wallet first.")?;
    if tx.txid() != txid {
        return Err("Transaction identifier mismatch.");
    }
    let account_data = db
        .get_account(account)
        .map_err(|_| "Cannot read receiving account.")?
        .ok_or("Unknown receiving account.")?;
    let key = account_data
        .ufvk()
        .ok_or("The account needs full viewing capability.")?;
    let received = decrypt_transaction(
        &TEST_NETWORK,
        Some(height),
        Some(tip),
        &tx,
        &std::collections::HashMap::from([(account, key.clone())]),
    );
    let sapling = received
        .sapling_outputs()
        .iter()
        .filter(|out| {
            out.transfer_type() == TransferType::Incoming
                && address.to_sapling_address() == Some(out.note().recipient())
        })
        .map(|out| out.note_value().into_u64());
    // Both pools use the same Orchard receiver in a Unified Address.
    let receiver = match &address {
        Address::Unified(ua) => ua.orchard(),
        _ => None,
    };
    let orchard = received
        .orchard_outputs()
        .iter()
        .chain(received.ironwood_outputs())
        .filter(|out| {
            out.transfer_type() == TransferType::Incoming
                && receiver == Some(&out.note().0.recipient())
        })
        .map(|out| out.note().0.value().inner());
    let mut outputs = sapling.chain(orchard);
    if outputs.next() != Some(amount.into_u64()) || outputs.next().is_some() {
        return Err("Expected one incoming shielded output for the exact recipient and amount.");
    }
    Ok(depth)
}

#[cfg(test)]
mod tests {
    use super::prepare_testnet;
    use zcash_client_backend::data_api::{
        Account,
        testing::{AddressType, TestBuilder},
    };
    use zcash_client_sqlite::testing::{BlockCache, db::TestDbFactory};
    use zcash_primitives::block::BlockHash;
    use zcash_protocol::{
        consensus::{NetworkUpgrade, Parameters, TEST_NETWORK},
        local_consensus::LocalNetwork,
        value::Zatoshis,
    };

    #[test]
    fn checks_mined_ironwood_payment() {
        unified_payment(NetworkUpgrade::Nu8);
    }

    #[test]
    fn checks_mined_orchard_payment() {
        unified_payment(NetworkUpgrade::Nu6);
    }

    fn unified_payment(upgrade: NetworkUpgrade) {
        use zcash_client_backend::data_api::testing::IronwoodFvk;
        use zcash_keys::{address::Address, keys::UnifiedAddressRequest};
        let ironwood = upgrade == NetworkUpgrade::Nu8;
        let height = TEST_NETWORK.activation_height(upgrade).unwrap();
        let mut state = TestBuilder::new()
            .with_network(LocalNetwork::new(&[(upgrade, height)]).unwrap())
            .with_block_cache(BlockCache::new())
            .with_data_store_factory(TestDbFactory::default())
            .with_account_from_sapling_activation(BlockHash([0; 32]))
            .build();
        let from = state.test_account().unwrap().clone();
        let recipient = Address::Unified(Box::new(
            from.usk()
                .default_address(UnifiedAddressRequest::SHIELDED)
                .0,
        ));
        let to = recipient.encode(&TEST_NETWORK);
        let view = state.test_account_orchard().unwrap().clone();
        let amount = Zatoshis::const_from_u64(50_000_000);
        let external = AddressType::DefaultExternal;
        let (first, _, nf) = if ironwood {
            state.generate_next_block(&IronwoodFvk(view), external, amount)
        } else {
            state.generate_next_block(&view, external, amount)
        };
        for _ in 0..10 {
            state.generate_empty_block();
        }
        state.scan_cached_blocks(first, 11);
        let invoice = include_str!("../../../examples/invoice.zko");
        let bytes = prepare_testnet(
            state.wallet_mut(),
            from.id(),
            &mut rand::rng(),
            invoice,
            &to,
        )
        .unwrap();
        let pczt = pczt::Pczt::parse(&bytes).unwrap();
        let pool = if ironwood {
            pczt.ironwood()
        } else {
            pczt.orchard()
        };
        assert!(pool.actions().iter().any(|a| {
            a.output().user_address().as_deref() == Some(to.as_str())
                && *a.output().value() == Some(25_000_000)
        }));
        assert!(pool.actions().iter().any(|a| {
            a.spend().nullifier() == &nf.to_bytes() && a.spend().spend_auth_sig().is_none()
        }));
        let txid = state
            .create_standard_transaction(
                &from,
                recipient.to_zcash_address(state.network()),
                Zatoshis::const_from_u64(25_000_000),
            )
            .unwrap()
            .head;
        let (mined, _) = state.generate_next_block_including(txid);
        state.scan_cached_blocks(mined, 1);
        let check = |source| {
            super::check_testnet_receipt(
                state.wallet(),
                from.id(),
                txid,
                source,
                &to,
                mined,
                std::num::NonZeroU32::MIN,
            )
        };
        assert_eq!(check(invoice), Ok(1));
        assert!(check(&invoice.replace("0.25", "0.24")).is_err());
    }

    #[test]
    fn prepares_unsigned_invoice_from_scanned_shielded_notes() {
        let invoice = include_str!("../../../examples/invoice.zko");
        let recipient = "ztestsapling1qqqqqqqqqqqqqqqqqqcguyvaw2vjk4sdyeg0lc970u659lvhqq7t0np6hlup5lusxle75ss7jnk";
        let upgrade = NetworkUpgrade::Nu6;
        let height = TEST_NETWORK.activation_height(upgrade).unwrap();
        let mut state = TestBuilder::new()
            .with_network(LocalNetwork::new(&[(upgrade, height)]).unwrap())
            .with_block_cache(BlockCache::new())
            .with_data_store_factory(TestDbFactory::default())
            .with_account_from_sapling_activation(BlockHash([0; 32]))
            .build();
        let account = state.test_account().unwrap().id();
        let viewing = state.test_account_sapling().unwrap().clone();
        let (first, _, _) = state.generate_next_block(
            &viewing,
            AddressType::DefaultExternal,
            Zatoshis::const_from_u64(50_000_000),
        );
        for _ in 0..10 {
            state.generate_empty_block();
        }
        state.scan_cached_blocks(first, 11);
        let mut rng = rand::rng();
        let db = state.wallet_mut();
        assert!(prepare_testnet(db, account, &mut rng, invoice, "invalid").is_err());
        assert!(
            prepare_testnet(
                db,
                account,
                &mut rng,
                &invoice.replace("0.25", "0.50"),
                recipient
            )
            .is_err()
        );
        let bytes = prepare_testnet(db, account, &mut rng, invoice, recipient).unwrap();
        let pczt = pczt::Pczt::parse(&bytes).unwrap();
        let spends = pczt.sapling().spends();
        assert_eq!(spends.len(), 1);
        assert!(spends[0].spend_auth_sig().is_none());
        assert!(
            pczt.sapling()
                .outputs()
                .iter()
                .any(|output| output.user_address().as_deref() == Some(recipient)
                    && *output.value() == Some(25_000_000))
        );
        let receiving =
            zcash_keys::address::Address::Sapling(Box::new(viewing.default_address().1));
        let to = receiving.encode(&TEST_NETWORK);
        let from = state.test_account().cloned().unwrap();
        let txid = state
            .create_standard_transaction(
                &from,
                receiving.to_zcash_address(state.network()),
                Zatoshis::const_from_u64(25_000_000),
            )
            .unwrap()
            .head;
        let check = |db: &_, dest: &str, src: &str, min, depth| {
            super::check_testnet_receipt(
                db,
                account,
                txid,
                src,
                dest,
                min,
                std::num::NonZeroU32::new(depth).unwrap(),
            )
        };
        assert!(check(state.wallet(), &to, invoice, first, 1).is_err());
        let (mined, _) = state.generate_next_block_including(txid);
        state.generate_empty_block();
        state.scan_cached_blocks(mined, 2);
        assert_eq!(check(state.wallet(), &to, invoice, mined, 2), Ok(2));
        assert!(check(state.wallet(), &to, invoice, mined, 3).is_err());
        assert!(check(state.wallet(), &to, invoice, mined + 1, 1).is_err());
        assert!(check(state.wallet(), recipient, invoice, mined, 1).is_err());
        assert!(
            check(
                state.wallet(),
                &to,
                &invoice.replace("0.25", "0.24"),
                mined,
                1
            )
            .is_err()
        );
    }
}
