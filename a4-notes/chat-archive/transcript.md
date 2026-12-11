# A4 team chat: Karmanyaah and Arnav

Our Discord DMs about A4, from the first auction (Mon Nov 9, 2026) to the Round 9 build (Dec 10). Times are Central. Earlier messages (A2/A3) are not included, and some lines were removed: personal data, crude jokes, remarks about classmates and staff, and other courses. Images and agreement files sit in [media/](media/).

## Monday, November 9, 2026

- **karmanyaah** 12:50 PM

  ![555_1796943561218_30.png](media/555_1796943561218_30.png)
- **karmanyaah** 12:51 PM: we just need to find 2-3 teams to partner w/ it looks likel
- **karmanyaah** 12:51 PM: to be able to jump accross the ring
- **karmanyaah** 12:53 PM: the thing we need to decide for today's auction is do we spend or wait
- **karmanyaah** 12:53 PM: i imagine prices will be lower than later now because some ppl might not have started, and most people don't have default strategies
- **karmanyaah** 12:53 PM: and some ppl may forget
- **karmanyaah** 12:53 PM: so it is advantageous to spend our 100cr todya
- **karmanyaah** 12:53 PM: but also we don't know what we should get and don't have cooperation setup
- **karmanyaah** 12:53 PM: to split links and stuff
- **Arnav Batra** 2:17 PM: So we are trading off a better rate for how well we will utilize the asset
- **karmanyaah** 5:18 PM: apparently the game is built off catan
- **karmanyaah** 5:18 PM: so dont ttrade w/ teh winners
- **karmanyaah** 5:18 PM: i need to learn catan
- **Arnav Batra** 5:34 PM: gotcha
- **Arnav Batra** 5:34 PM: me too
- **karmanyaah** 5:47 PM: Auction closes Wednesday so no rush
- **Arnav Batra** 6:24 PM: ok fire
- **karmanyaah** 9:06 PM
- **Arnav Batra** 9:10 PM: Goals for today:
  - Base switch
  - Switch ready to submit (MVP that makes all the submissions, high-fidelity logger that we can use to see what traffic looks like)
  - Place bids in auctions and know the upper bounds on the hardware that we want

## Tuesday, November 10, 2026

- **karmanyaah** 12:21 AM

  ![575_1796943562880_31.png](media/575_1796943562880_31.png)
- **Arnav Batra** 12:52 PM: looks like we get both our logs and the replay
- **Arnav Batra** 12:53 PM: this is what the replay gives us

  ![577_1796943565174_32.png](media/577_1796943565174_32.png)
- **karmanyaah** 12:53 PM: do u have time to implement the log part today
- **Arnav Batra** 12:53 PM: yeah I think so
- **karmanyaah** 12:53 PM: oh interesting
- **karmanyaah** 12:53 PM: this is like basically everything?
- **karmanyaah** 12:53 PM: if its full header
- **Arnav Batra** 12:53 PM: Yeah lol
- **karmanyaah** 12:53 PM: i dont know what we would want to log
- **Arnav Batra** 12:53 PM: I asked on Ed if we get both
- **Arnav Batra** 12:53 PM: because if so, lowk OP
- **Arnav Batra** 12:53 PM: could you take a look at dynamic queue resizing by any chance
- **Arnav Batra** 2:36 PM: I uploaded a dry run
- **Arnav Batra** 2:51 PM: Some of the auctioned items are not bidded on, but rather bought
- **Arnav Batra** 2:52 PM: we should probably think today on if there's something we want to lock in hardware-wise
- **karmanyaah** 3:35 PM
- **karmanyaah** 3:35 PM: wtf
- **karmanyaah** 3:35 PM: they rejected peering in both worlds
- **karmanyaah** 3:36 PM: which one?
- **karmanyaah** 3:36 PM: i thought they're all limited
- **Arnav Batra** 3:38 PM: nvm you're right
- **Arnav Batra** 3:38 PM: https://github.com/ABatraCS/Networks-P1/pull/38
- **karmanyaah** 3:40 PM: wait im confused then
- **karmanyaah** 3:40 PM: does the border ledger come from sim runs only?
- **karmanyaah** 3:40 PM: what is he saying about no report
- **Arnav Batra** 3:40 PM: idek atp
- **Arnav Batra** 3:41 PM: but I think all the useful logging has to be ours
- **karmanyaah** 3:41 PM: ok what do youh ave rn?
- **karmanyaah** 3:41 PM: do you have the stuff ported over?
- **karmanyaah** 3:41 PM: from a3
- **karmanyaah** 3:41 PM: like basic traffic and stuff
- **Arnav Batra** 3:41 PM: nope not yet because I was under the impression that the report does useful shit
- **Arnav Batra** 3:41 PM: gonna port it over now
- **karmanyaah** 3:42 PM: interesting
- **karmanyaah** 3:42 PM: im so confused
- **Arnav Batra** 3:42 PM: me too
- **Arnav Batra** 3:42 PM: I made a reply to my original ed post confirming that we get both
- **Arnav Batra** 3:42 PM: I assume that they'll respond and say no
- **Arnav Batra** 3:42 PM: but the safest thing to do rn is to just log everything that we see as useful
- **karmanyaah** 3:44 PM: yeah
- **Arnav Batra** 3:44 PM: man this shit is so scuffed
- **Arnav Batra** 4:03 PM: dawg just sent one of our PRs in the LHRe slack
- **Arnav Batra** 4:03 PM: fat fingered that shit
- **karmanyaah** 4:18 PM: lmao
- **karmanyaah** 4:18 PM
- **Arnav Batra** 4:21 PM: currently we're sitting at a whole negative monies on the practice run
- **Arnav Batra** 4:21 PM: doesn't really matter for run 1 but if there's something we can do to make our routing... not shit...
- **karmanyaah** 4:21 PM: need logs
- **karmanyaah** 4:21 PM: to see whats getting dropped
- **karmanyaah** 4:21 PM: + latencies
- **Arnav Batra** 4:21 PM: true
- **karmanyaah** 4:30 PM: wtf
- **karmanyaah** 4:30 PM: rip
- **Arnav Batra** 4:30 PM: yeah
- **karmanyaah** 4:30 PM: bro my facebook marketplace is full of weird shit for some reason
- **karmanyaah** 4:31 PM: i put in jarell to be between austin and belton
- **Arnav Batra** 4:31 PM: "for some reason"
- **karmanyaah** 4:31 PM: 😭
- **karmanyaah** 4:31 PM: idk what they doing up there
- **Arnav Batra** 4:31 PM: your algorithm knows you
- **karmanyaah** 4:32 PM

  ![648_1796943568979_35.png](media/648_1796943568979_35.png)
- **karmanyaah** 4:32 PM: @arnav
- **Arnav Batra** 4:40 PM: yeah I caught that
- **Arnav Batra** 4:40 PM: I'm enveloping those changes in the p3 merge stuff
- **karmanyaah** 4:42 PM: should we ask on ed?
- **Arnav Batra** 4:43 PM: yeah
- **karmanyaah** 4:43 PM: cuz its like a waste of 7/8 of our limit
- **Arnav Batra** 6:28 PM: gonna reject this

  ![655_1796943570180_36.png](media/655_1796943570180_36.png)
- **Arnav Batra** 6:28 PM: idt we can currently support 90% on time
- **karmanyaah** 6:50 PM: i mean
- **karmanyaah** 6:50 PM: do u want to just go for it
- **karmanyaah** 6:50 PM: we can text them we haven't tested properly
- **karmanyaah** 6:50 PM: but this round doesn't count anyway
- **karmanyaah** 6:51 PM: im texting them
- **Arnav Batra** 6:52 PM: ok coo
- **Arnav Batra** 6:53 PM: about to run a dry run then off to you
- **karmanyaah** 6:53 PM: ok sg
- **Arnav Batra** 7:01 PM: should be good for you to start working off of it
- **Arnav Batra** 7:01 PM: gonna upload my logs and increase logging
- **karmanyaah** 7:08 PM: ok
- **karmanyaah** 7:25 PM: i dont think the queues r making a difference
- **karmanyaah** 7:25 PM: because there's no congestion control
- **karmanyaah** 7:26 PM: need to think this through on how to do traffic prio w/o it
- **Arnav Batra** 7:26 PM: gotcha
- **karmanyaah** 7:34 PM: might be cooked my laptop is abt to die
- **Arnav Batra** 7:34 PM: shiet
- **karmanyaah** 7:34 PM: i was implementing blocking for outgoing traffic
- **karmanyaah** 7:34 PM: but idk if that'll affect things that much
- **Arnav Batra** 7:34 PM: yeah lowk I'm down to just submit
- **Arnav Batra** 7:34 PM: especially since this round doesn't matter
- **karmanyaah** 7:35 PM: yeah i mean ur latest iteration is up right
- **Arnav Batra** 7:35 PM: yeah it is
- **Arnav Batra** 7:35 PM: I'll submit when this new logging is done too
- **karmanyaah** 7:35 PM: ok nice
- **Arnav Batra** 7:37 PM: assuming my agents finish in time
- **Arnav Batra** 7:57 PM: ok submitted
- **karmanyaah** 7:57 PM: Yay tysm goat
- **Arnav Batra** 8:00 PM: no problemo

## Wednesday, November 11, 2026

- **Arnav Batra** 12:51 PM: we have world 1 and world 4 offers for bidding on the cross world link
- **Arnav Batra** 12:52 PM: we should meet tonight to work
- **Arnav Batra** 12:54 PM: @karmanyaah auction closes in 7 hours so we need to make choices
- **karmanyaah** 1:03 PM: Are we meeting 6 to 8?
- **karmanyaah** 1:03 PM: Or I can cook on my own I have that time in my calendar
- **karmanyaah** 1:03 PM: Let me look
- **Arnav Batra** 1:03 PM: I can't meet until like 10ish
- **Arnav Batra** 1:03 PM: Yeah that works perfectly
- **Arnav Batra** 1:04 PM: we can cook on our own and then meet later tn?
- **Arnav Batra** 1:04 PM: I have an agent on figuring out how we can make dynamically resizing queues / traffic priority worthwhile
- **Arnav Batra** 4:07 PM: https://github.com/ABatraCS/Networks-P1/pull/42
- **Arnav Batra** 4:07 PM: Some bullshit
- **Arnav Batra** 6:07 PM: ok lmk what progress you make, esp on like auctions and stuff
- **Arnav Batra** 6:07 PM: I'm down to go in on a bid with the people that offered
- **Arnav Batra** 6:10 PM: probably worth figuring out the cross-world link earlier, but bidding for the other stuff at the last minute as you said earlier
- **karmanyaah** 6:46 PM: btw
- **karmanyaah** 6:46 PM: we might've actually run into gold

  ![703_1796943571709_37.png](media/703_1796943571709_37.png)
- **karmanyaah** 6:47 PM

  ![704_1796943574664_38.png](media/704_1796943574664_38.png)
- **Arnav Batra** 6:47 PM: HOLY SHIT
- **karmanyaah** 6:47 PM: lol
- **karmanyaah** 6:47 PM: i'll have to check it out
- **karmanyaah** 6:47 PM: anyway i texted the ppl back
- **Arnav Batra** 6:47 PM: ok fire
- **Arnav Batra** 6:47 PM: I have some stuff in that PR I sent you
- **Arnav Batra** 6:47 PM: seems to do better than our standard switch
- **Arnav Batra** 6:47 PM: got my claude reviewing it
- **karmanyaah** 6:52 PM: yeah i'll look at it but im gonna make a report figuring out the impact of different hardware for the auction first
- **Arnav Batra** 6:52 PM: yeah sounds good
- **Arnav Batra** 6:52 PM: I feel like this is gonna become a case where a bunch of prs rely on other PRs
- **Arnav Batra** 6:53 PM: so let's set up our agents to explicitly reference (or stack)
- **karmanyaah** 7:15 PM: https://claude.ai/artifact/FfBZ3FdwT4mZmcYYMWeyfB

  ![717_1796943578564_39.jpg](media/717_1796943578564_39.jpg)
- **karmanyaah** 7:16 PM: - consider dropping east/west home traffic instead of sending it over tier 1 when link is down
- **Arnav Batra** 7:17 PM: yup got it
- **karmanyaah** 7:25 PM: i made it link share
- **karmanyaah** 7:25 PM: or do u want to edit
- **Arnav Batra** 7:25 PM: nah this is good
- **karmanyaah** 7:30 PM

  ![725_1796943579864_40.png](media/725_1796943579864_40.png)
- **karmanyaah** 7:31 PM: making a full derivation
- **karmanyaah** 7:31 PM: let me ask some other ppl if they're down to split
- **karmanyaah** 7:31 PM: i think in at least two worlds we should go ham on microwave
- **Arnav Batra** 7:32 PM: yeah sounds good
- **Arnav Batra** 7:32 PM: the move in the early rounds is to try different viable strategies
- **Arnav Batra** 7:33 PM: on a side note, I'm researching ways to pull some ...unethical business practices... with our settlement wasms
- **Arnav Batra** 7:33 PM: also fyi round starts at 10a tomorrow lol, I missed that
- **karmanyaah** 7:34 PM: https://claude.ai/artifact/1BKik6Q5XnXAewgdg8aW2j
- **karmanyaah** 7:34 PM: wait wtf
- **Arnav Batra** 7:34 PM: yeah
- **Arnav Batra** 7:34 PM: here can you put these in P4-main
- **Arnav Batra** 7:34 PM: or, in a docs branch
- **karmanyaah** 7:34 PM: my other hot take is lets buy a 200mb port while its cheap
- **karmanyaah** 7:34 PM: cuz my claude is saying its not full
- **karmanyaah** 7:34 PM: but like
- **karmanyaah** 7:34 PM: the point is we can offer dirt cheap transit
- **Arnav Batra** 7:34 PM: yeah agreed
- **karmanyaah** 7:34 PM: and outcompete everyone else if we get a cheap link
- **Arnav Batra** 7:34 PM: chip rates
- **karmanyaah** 7:34 PM: like <10 cr
- **Arnav Batra** 7:35 PM: ok yeah down
- **Arnav Batra** 7:35 PM: feel free to send it
- **karmanyaah** 7:41 PM: i texted everyone
- **karmanyaah** 7:41 PM: thats opposite from us
- **Arnav Batra** 7:42 PM: yeah sg
- **karmanyaah** 7:43 PM: bru https://edstem.org/us/courses/102831/discussion/8507375
- **karmanyaah** 7:43 PM: tspmo
- **Arnav Batra** 7:44 PM: FUCK
- **karmanyaah** 7:44 PM: im gonna try to spend 50ish in 3 worlds on upgrades, and save all in one, no heuristics just vibes wdyt
- **Arnav Batra** 7:46 PM: I think that's a good idea
- **Arnav Batra** 7:46 PM: wait, why wouldn't we just buy some switch upgrade for the last world
- **Arnav Batra** 7:46 PM: doesn't hurt us
- **Arnav Batra** 7:46 PM: and I think there's a credit cap
- **karmanyaah** 7:47 PM: the credit cap is 200
- **karmanyaah** 7:48 PM: i imagine if many ppl have 200
- **karmanyaah** 7:48 PM: teh cross world link will go for 400
- **karmanyaah** 7:48 PM: or so
- **Arnav Batra** 7:49 PM: fair
- **Arnav Batra** 7:49 PM: do we bid on the cross link every round?
- **karmanyaah** 8:00 PM: The repairs are going up to 60s
- **karmanyaah** 8:00 PM: Wdyt
- **karmanyaah** 8:00 PM: I think these ppl r gonna work their way up to 100
- **karmanyaah** 8:01 PM: @arnav
- **Arnav Batra** 8:01 PM: I think it's also gonna go higher
- **karmanyaah** 8:01 PM

  ![770_1796943587562_41.jpg](media/770_1796943587562_41.jpg)
- **karmanyaah** 8:01 PM: What's the move
- **karmanyaah** 8:01 PM: Do we match
- **Arnav Batra** 8:01 PM: Yes
- **Arnav Batra** 8:01 PM: Let's do it
- **Arnav Batra** 8:01 PM: But don't go higher i think
- **karmanyaah** 8:07 PM: I have two rn
- **karmanyaah** 8:08 PM: Everything else is 70+
- **Arnav Batra** 8:18 PM: damn
- **Arnav Batra** 8:18 PM: two is good tho
- **karmanyaah** 8:19 PM: ok well fuck
- **karmanyaah** 8:19 PM: its all cooked
- **karmanyaah** 8:19 PM: the prices went up to 98 at the end
- **Arnav Batra** 8:20 PM: fuck
- **Arnav Batra** 8:21 PM: we have some world1 stuff tho
- **Arnav Batra** 8:23 PM: PR 43 has some stuff to stop sending customer traffic over tier 1
- **Arnav Batra** 8:24 PM

  ![786_1796943589873_42.png](media/786_1796943589873_42.png)
- **Arnav Batra** 8:24 PM: lmao
- **karmanyaah** 8:32 PM: Compared to?
- **karmanyaah** 8:32 PM: -smth?
- **Arnav Batra** 8:32 PM: compared to how the starter code performs
- **karmanyaah** 8:32 PM: Yeah
- **Arnav Batra** 8:32 PM: oh, compared to allowing peered traffic over tier 1
- **karmanyaah** 8:32 PM: But idk if it's a good idea to remove corporate since that's delivery squared but will take a closer look
- **Arnav Batra** 8:33 PM: yeah true
- **Arnav Batra** 8:33 PM: corporate as in our corporate customers
- **Arnav Batra** 8:33 PM: we don't get anything from our peers's customers
- **Arnav Batra** 8:40 PM: dyw meet tonight at 10ish
- **Arnav Batra** 8:50 PM: just confirming
- **Arnav Batra** 8:51 PM: all of the things that we got are ours in perpetuity
- **karmanyaah** 8:59 PM: Do u want chai
- **Arnav Batra** 10:00 PM: Yes pls
- **Arnav Batra** 10:00 PM: Ok omw
- **Arnav Batra** 10:00 PM: Lol

## Thursday, November 12, 2026

- **karmanyaah** 6:08 AM: submitted
- **Arnav Batra** 8:31 AM: Thanks goat
- **karmanyaah** 1:15 PM: we're #1 in world 4
- **Arnav Batra** 1:15 PM: Yeah lol
- **karmanyaah** 1:15 PM: 7th place
- **Arnav Batra** 1:15 PM: We did not do well in w3
- **Arnav Batra** 1:15 PM: P10,10,16,1
- **karmanyaah** 1:15 PM: w3 is hella chopped
- **karmanyaah** 1:15 PM: yeah
- **karmanyaah** 1:15 PM: and idk what 123455 is doing in 1
- **karmanyaah** 1:22 PM: i dont think anyone saw the backup transit requests in time
- **Arnav Batra** 1:22 PM: Yeah none of them went through
- **Arnav Batra** 1:22 PM: Pulling down logs and pushing them
- **Arnav Batra** 1:32 PM: We should try to lean more heavily on transit agreements
- **Arnav Batra** 1:32 PM: Especially where we have the extra bandwidth
- **Arnav Batra** 1:33 PM: We can sell cheaper transit and get chip money
- **karmanyaah** 2:51 PM: in class lets pretend we got cooked
- **karmanyaah** 2:51 PM: just for shits and gigles
- **Arnav Batra** 2:55 PM: Lmao yeah
- **Arnav Batra** 3:41 PM: what if we have two model archetypes
- **Arnav Batra** 3:41 PM: one is a good model that attempts to optimize our switch using business ethical tactics
- **Arnav Batra** 3:41 PM: and one is "evil computa" that just creates predatory practices
- **Arnav Batra** 3:47 PM: we should also organize all our data into one dashboard
- **karmanyaah** 3:48 PM: i mean idk what the point of ethical practices per se is
- **karmanyaah** 3:48 PM: like whateve'rs in the rules goes right
- **Arnav Batra** 3:48 PM: true, we should just be predatory up to the bound of not getting our shit flagged and reversed
- **karmanyaah** 3:49 PM: ig emulating real world might be better to get some sort of steady state in agreements
- **karmanyaah** 3:49 PM: such as transit cost direction and stuff
- **Arnav Batra** 3:49 PM: I think an insight from how we worked last night is that a big part of decisions is gut feeling about the trustworthiness of potential actors
- **karmanyaah** 3:49 PM: like to get ahead on game theory
- **Arnav Batra** 3:49 PM: yeah
- **karmanyaah** 3:49 PM: yeah
- **karmanyaah** 3:49 PM: good point
- **karmanyaah** 3:49 PM: and their vulnerability
- **karmanyaah** 3:50 PM: esp since now prices on ledger are secret
- **karmanyaah** 3:50 PM: which they weren't before
- **Arnav Batra** 3:50 PM: We should approach this like any open-card game
- **Arnav Batra** 3:50 PM: oh I did not notice that
- **Arnav Batra** 3:50 PM: so something to realize here is that traditional GT doesn't exactly 1:1 apply since people don't make the greediest optimal decision
- **Arnav Batra** 3:51 PM: generally everyone is afraid to make large offers/asks
- **Arnav Batra** 4:34 PM: `tools/dashboard` has a plan I'm iterating on for the site
- **Arnav Batra** 4:35 PM: plan is extremely bare bones rn
- **Arnav Batra** 4:35 PM: but I'm trying to make sure it doesn't do anything except what can be directly inferred from the data
- **karmanyaah** 4:37 PM: idt its pushed right
- **Arnav Batra** 4:37 PM: wdym
- **karmanyaah** 4:38 PM: are you just cooking or do u want me to check it out
- **Arnav Batra** 4:38 PM: mostly just cooking rn
- **karmanyaah** 7:45 PM: accepted lan lords w1 as agreed
- **Arnav Batra** 7:45 PM: Yeah sg
- **karmanyaah** 7:45 PM: oh wtf

  ![853_1796943592670_43.png](media/853_1796943592670_43.png)
- **Arnav Batra** 7:45 PM: Yeah was about to mention gpt's offer
- **karmanyaah** 7:45 PM: this is such a good offer why
- **Arnav Batra** 7:45 PM: Really good
- **Arnav Batra** 7:46 PM: Bc the people are under inflating
- **Arnav Batra** 7:46 PM: Even when we were implementing claude was saying that market price id actually higher than what people have been selling for

## Friday, November 13, 2026

- **Arnav Batra** 12:48 AM: gentlemen we have visualization
- **Arnav Batra** 12:49 AM: the thing to judge the relative impact of actions isn't built yet, but that's next
- **Arnav Batra** 12:49 AM: when my limit resets this morning

## Sunday, November 15, 2026

- **karmanyaah** 2:32 PM: wait this dashboard is goated
- **karmanyaah** 2:33 PM: what if we fuck someone over by giving them like 78ms delayed call traffic
- **karmanyaah** 2:34 PM: and then having a huge refund
- **karmanyaah** 2:53 PM: turning this into
- **karmanyaah** 2:53 PM

  ![866_1796943595666_45.png](media/866_1796943595666_45.png)
- **karmanyaah** 2:55 PM

  ![867_1796943597674_46.png](media/867_1796943597674_46.png)
- **karmanyaah** 2:55 PM

  ![868_1796943598967_47.png](media/868_1796943598967_47.png)
- **Arnav Batra** 3:44 PM: Holy shit
- **Arnav Batra** 3:44 PM: Yes
- **Arnav Batra** 9:08 PM: Ok done with this fucked up design review
- **Arnav Batra** 9:08 PM: We should grind tmrw if you're free

## Monday, November 16, 2026

- **Arnav Batra** 3:58 PM: @karmanyaah pushed the arena update from the website to p4-main
- **karmanyaah** 4:05 PM: wow there's a lot of new things being auctioned
- **karmanyaah** 4:49 PM: I'll be free at 7
- **Arnav Batra** 4:49 PM: ok perf, I can do that
- **Arnav Batra** 7:00 PM: Omw no rush
- **karmanyaah** 7:02 PM: Walking back
- **Arnav Batra** 10:14 PM: look at Anycast Badgers in world 1. They belive they are an LLM Imposter. Note that they have accepted peering requests in other worlds so they are "Active." I don't believe they really gaf about the game. Let's test a...lucrative for us... settlement on them

## Tuesday, November 17, 2026

- **Arnav Batra** 12:44 PM: Stray otters is trying to reject us buying backup transit and instead buy from us for $1/Mb
- **Arnav Batra** 1:34 PM: If they are adamant about buying from us and not selling, we may want to abort the sale to jknetwork and attempt to buy from them instead
- **karmanyaah** 1:54 PM

  ![883_1796943602258_49.png](media/883_1796943602258_49.png)

  ![883_1796943604556_50.png](media/883_1796943604556_50.png)
- **Arnav Batra** 1:56 PM: Nice
- **Arnav Batra** 1:56 PM: The second one should solve our issue
- **Arnav Batra** 3:53 PM: tn or tomorrow let's send out a joint cache agreeement
- **karmanyaah** 3:53 PM: ya fs
- **karmanyaah** 4:02 PM: look at  harness/W4/notes.md
- **karmanyaah** 4:03 PM

  ![890_1796943606356_51.png](media/890_1796943606356_51.png)
- **Arnav Batra** 4:04 PM: yup looking
- **Arnav Batra** 4:07 PM: yeah we should probably just sell
- **Arnav Batra** 4:09 PM: boooooo
- **karmanyaah** 4:09 PM
- **Arnav Batra** 4:09 PM: 🙁
- **Arnav Batra** 4:10 PM: bruh all the AIs are realizing that they overbought on transit
- **Arnav Batra** 4:10 PM: all the offers were withdrawn
- **karmanyaah** 4:11 PM: i see
- **karmanyaah** 4:11 PM: i mean realistically they just need 1 person per neighboring sector
- **karmanyaah** 4:11 PM: so first movers advantage?
- **Arnav Batra** 4:12 PM: probably
- **karmanyaah** 4:12 PM: bro what
- **Arnav Batra** 4:13 PM: lol
- **Arnav Batra** 4:13 PM: do it
- **karmanyaah** 4:13 PM: prompt engineer
- **Arnav Batra** 4:13 PM: money money money
- **karmanyaah** 4:13 PM: pull
- **Arnav Batra** 4:14 PM: yeah I think this was already established
- **Arnav Batra** 4:15 PM: unfortch we're just waiting on everyone esle
- **Arnav Batra** 4:15 PM: since we already sent out the broad peering reqs
- **karmanyaah** 4:15 PM: theres ones missing i think
- **karmanyaah** 4:15 PM: not just pending
- **Arnav Batra** 4:15 PM: oh fr
- **Arnav Batra** 4:15 PM: lemme check
- **karmanyaah** 4:15 PM: pull again
- **Arnav Batra** 4:16 PM: yup
- **Arnav Batra** 4:16 PM: ok gonna make that peering wasm
- **Arnav Batra** 4:16 PM: oh looks like we're missing a lot over all 3 incident sectors
- **Arnav Batra** 4:17 PM: I don't think the list of missing/pending is right lowk
- **karmanyaah** 4:17 PM: let me double check
- **Arnav Batra** 4:19 PM: actually I think it's right
- **Arnav Batra** 4:19 PM: idk how we missed these. fixing
- **Arnav Batra** 4:22 PM: submitting peerings for everyone
- **karmanyaah** 4:24 PM: good to know
- **Arnav Batra** 4:24 PM: very
- **Arnav Batra** 4:24 PM: starting round 4 we should be making very shady deals
- **Arnav Batra** 4:26 PM: ok sent all
- **karmanyaah** 4:34 PM: working on the pr for heartbeats
- **karmanyaah** 4:34 PM: almost done
- **Arnav Batra** 4:34 PM: sweet sg
- **Arnav Batra** 5:32 PM

  ![934_1796943610073_53.png](media/934_1796943610073_53.png)
- **Arnav Batra** 6:08 PM: @karmanyaah stray otters down for bidirectional backup
- **Arnav Batra** 6:13 PM: 0.6/0.6/15/4
- **Arnav Batra** 6:46 PM: I think it makes sense for us to sell transit to 123455 on world 4
- **Arnav Batra** 6:46 PM: but we should deeply analyze what they sent us after the run is over
- **karmanyaah** 7:31 PM

  ![939_1796943612064_54.png](media/939_1796943612064_54.png)
- **karmanyaah** 7:32 PM: we can snoop on who they're forwarding
- **Arnav Batra** 7:37 PM: yeah exactly
- **Arnav Batra** 7:58 PM: ok in meeting rn, u good to keep grinding?
- **Arnav Batra** 7:59 PM: looking into transit strategies passivelt
- **karmanyaah** 7:59 PM: Ya I'm analyzing w2 transit routing
- **Arnav Batra** 7:59 PM: ok fire
- **karmanyaah** 8:22 PM: signing both, the way redbull's links work our trading traffic will never reach any other as anyway. 123455 being seperate ( but same price) just provides us more redundancy
- **karmanyaah** 8:22 PM: against ixp failures or whatever, that half keeps funcitoninig
- **karmanyaah** 8:23 PM: not forwarding either to our transit customers
- **Arnav Batra** 8:23 PM: yeah, we can choose to not send over one of the cross-world links if necessary
- **Arnav Batra** 8:23 PM: cool with that
- **Arnav Batra** 8:24 PM: Rapid otters just sent a new agreeement shortening the rounds to 1
- **Arnav Batra** 8:24 PM: seems safe enough to me
- **karmanyaah** 8:27 PM: responded
- **Arnav Batra** 8:34 PM: we may also want to consider bidding on an ordinary link
- **Arnav Batra** 8:36 PM: we can target everything except trading and sell relatively affordable access to the rest of the link. We can then use that to act as a CDN for our neighbors and the people immediatley incident to the cross world link destination
- **karmanyaah** 9:19 PM: sent backup buy reqs to the other parties since the ones we alr have haven't responded
- **Arnav Batra** 9:19 PM: sounds godo
- **karmanyaah** 9:34 PM: essentially we are keeping video web trading on a dead link (when an ixp dies) to make it so that it starts immediately, since we wont send it over tier 1 later anyway

  ![958_1796943613358_55.png](media/958_1796943613358_55.png)
- **karmanyaah** 9:34 PM: but calls r being moved to tier1 with the hope that it makes it
- **karmanyaah** 9:34 PM: if a connection dies
- **karmanyaah** 9:34 PM: based on heartbeat
- **Arnav Batra** 9:35 PM: why wouldn't we do the same thing for calls?
- **Arnav Batra** 9:36 PM: ah nvm I get it
- **karmanyaah** 9:46 PM: lmao

  ![964_1796943614556_56.png](media/964_1796943614556_56.png)
- **karmanyaah** 9:46 PM: just impromptu made random transit agreements and gpt signed it
- **Arnav Batra** 9:49 PM: LMAO
- **Arnav Batra** 9:49 PM: I've been updating some docs
- **Arnav Batra** 9:49 PM: including our dubious shit doc
- **Arnav Batra** 9:49 PM: and a per-round design decision doc
- **Arnav Batra** 9:52 PM: ok lmk when switch submitted / if you need support
- **Arnav Batra** 9:56 PM: ok tuff ty
- **karmanyaah** 9:57 PM: submitted
- **Arnav Batra** 9:58 PM: ok tagging current remote HEAD as Round 3
- **karmanyaah** 9:58 PM: wait pushing
- **karmanyaah** 9:58 PM: ok good
- **karmanyaah** 9:59 PM: commits should have all info
- **Arnav Batra** 9:59 PM: fire
- **karmanyaah** 9:59 PM: yay
- **karmanyaah** 10:00 PM: we are getting fucked in w4 unfort
- **karmanyaah** 10:00 PM: cuz our sector neighbor didn't sign
- **karmanyaah** 10:01 PM: and w3
- **karmanyaah** 10:01 PM
- **Arnav Batra** 10:01 PM: fuck
- **Arnav Batra** 10:01 PM: jackass
- **Arnav Batra** 10:02 PM: ok we should think later tonight about what auction things to sign
- **Arnav Batra** 10:02 PM: maybe setting infra for those to go through tomorrow is a good use of our time

## Wednesday, November 18, 2026

- **Arnav Batra** 11:15 AM: @karmanyaah I'm free until 6 to figure out auctions
- **karmanyaah** 11:47 AM: making a hardware  dollar value chart
- **karmanyaah** 1:31 PM: sending a question to ritul
- **karmanyaah** 1:31 PM: about how multiple caches behave
- **karmanyaah** 1:31 PM: cuz theyre op
- **Arnav Batra** 1:31 PM: Yeah sg
- **Arnav Batra** 1:31 PM: Do u have analysis I can work off of?
- **karmanyaah** 1:35 PM: pushing 2 mins
- **Arnav Batra** 1:35 PM: Yup all g
- **karmanyaah** 1:37 PM: sent
- **karmanyaah** 1:37 PM: check hardware tab
- **karmanyaah** 1:37 PM: in main site
- **karmanyaah** 1:37 PM: its peering analysis
- **karmanyaah** 1:37 PM: cost analysis is bieng commited
- **karmanyaah** 1:40 PM

  ![1001_1796943617770_58.png](media/1001_1796943617770_58.png)
- **karmanyaah** 1:41 PM: ok nvm its at the bottom of the page
- **karmanyaah** 1:41 PM: im stuipd
- **karmanyaah** 1:42 PM

  ![1004_1796943619569_59.png](media/1004_1796943619569_59.png)
- **karmanyaah** 1:51 PM

  ![1005_1796943620883_60.png](media/1005_1796943620883_60.png)
- **karmanyaah** 1:51 PM: if we pull this off correctly
- **karmanyaah** 1:51 PM: we can ascend to 3rd place
- **Arnav Batra** 1:51 PM: Shared cache hella lucrative
- **Arnav Batra** 1:52 PM: Do we try it for worlds 2 and 3
- **karmanyaah** 1:54 PM: if this is anything like the last auction we just gotta go all in
- **Arnav Batra** 1:54 PM: yeah
- **karmanyaah** 1:55 PM: i dont know what else we'd do in the toher worlds
- **Arnav Batra** 1:55 PM: the issue is we gotta send out shared cache thing asap
- **karmanyaah** 1:55 PM: yeah i'll figure out who then send multiple agreements
- **karmanyaah** 1:55 PM: at increasing costs
- **Arnav Batra** 1:55 PM: cool sg
- **karmanyaah** 1:55 PM: so we can sign during auction (hoping partners cooperate)
- **Arnav Batra** 1:55 PM: I think there's also an argument for targeting w4
- **Arnav Batra** 1:56 PM: since that's where we've had the most success. However, testing stuff on w2 and w3 is safer
- **Arnav Batra** 2:02 PM: for the shared cache bids, it's worth being a bit more liberal with our money
- **Arnav Batra** 2:03 PM: because deterrance of others from bidding at the cost of more money is much better than penny pinching and being unable to cut another deal in time when we get outbid
- **Arnav Batra** 2:36 PM: Repair crew is probably more useful for us universally now that the storms are more impactfu;
- **Arnav Batra** 2:36 PM: that way we can reduce reliance on backup links
- **Arnav Batra** 3:53 PM: Was looking at cross-world links
- **Arnav Batra** 3:54 PM: seems to only get us reasonably 25.5 per customer we get to transit through that link and about 28 dollars of our own traffic
- **Arnav Batra** 3:55 PM: imo not worth the cost that we could put towards securing something else. useful if we want an insurance policy against getting outbid
- **Arnav Batra** 4:15 PM

  ![1027_1796943622014_61.png](media/1027_1796943622014_61.png)
- **karmanyaah** 4:23 PM: i texted everyone
- **karmanyaah** 4:23 PM: we are kinda showing our cards by telling them the amounts
- **karmanyaah** 4:23 PM: but hoping there's no cartels sharing info yet
- **Arnav Batra** 4:26 PM: yeah true
- **Arnav Batra** 4:26 PM: is the move to wait to define paid peering relationships until tomorrow
- **Arnav Batra** 4:26 PM: and say for now that it's just a peering thing that's mutually beneficial
- **Arnav Batra** 4:27 PM: depending on how the auction is looking, if we end up being unable to react with another bid we can shift to just doing a private content cache
- **Arnav Batra** 4:28 PM: since cutting Tier-1 by 40% is still hella cash, we just lose the ability to mess with other people
- **Arnav Batra** 4:33 PM: Burstlanterns, Jknetwork, 123455 all responded with yes
- **Arnav Batra** 5:00 PM: yo the website got ddosed
- **Arnav Batra** 5:00 PM

  ![1038_1796943624228_62.png](media/1038_1796943624228_62.png)
- **Arnav Batra** 5:05 PM: ok I got TA/LHR meetings from 6-8 but I do have agents running in the background and can text if anything comes up
- **Arnav Batra** 5:08 PM: the numbers are not reasonable because it's bad at predicting auction prices. Making an automation to pull every couple seconds so that we can graph auction prices over time, maybe get some cool insights on how to make bids

  ![1040_1796943625330_63.png](media/1040_1796943625330_63.png)
- **Arnav Batra** 6:03 PM: @karmanyaah auction and r4 pushed a day
- **karmanyaah** 6:20 PM: oh
- **Arnav Batra** 6:24 PM: NOPE I WAS WRONG
- **Arnav Batra** 6:24 PM: auction deadline now moved to 9pm today @karmanyaah
- **Arnav Batra** 6:25 PM: Round 4 is now tomorrow at 10p
- **Arnav Batra** 6:25 PM: the dude bait and switched us
- **karmanyaah** 6:30 PM: oh wtf
- **karmanyaah** 6:31 PM: i'll be online at 7:15 or so
- **karmanyaah** 6:31 PM: would it be possible for u to build the 25 equally split wasms
- **karmanyaah** 6:31 PM: with whoevers responded
- **karmanyaah** 6:31 PM: as yes
- **karmanyaah** 6:31 PM: to buying
- **karmanyaah** 6:31 PM: we should submit both one for east ixp and one for west
- **karmanyaah** 6:31 PM: to try to get a omnopoly
- **Arnav Batra** 6:33 PM: yeah I can
- **Arnav Batra** 6:33 PM: let me see who's responded, iirc it wasn't that many people
- **Arnav Batra** 6:34 PM: so some wasms will have <4 people
- **Arnav Batra** 7:12 PM: LAN lords is onto our bullshit llmao
- **karmanyaah** 7:12 PM: huh
- **karmanyaah** 7:12 PM: lm look
- **Arnav Batra** 7:12 PM: pushed wasms to examples/agreements/shared_cache
- **karmanyaah** 7:12 PM: js cleaning the office so i can parallelize working on this
- **Arnav Batra** 7:12 PM: yeah all g
- **Arnav Batra** 7:13 PM: they got scammed on the last joint bid so they're only willing to go if they can own
- **karmanyaah** 7:14 PM: lets just not respond
- **karmanyaah** 7:14 PM: or
- **karmanyaah** 7:15 PM: idk how we be like down but im not sharing who said yes to me
- **karmanyaah** 7:15 PM: fro the same reason
- **Arnav Batra** 7:16 PM: agreed
- **Arnav Batra** 7:16 PM: I say we drop them because scamming depends on us owning
- **Arnav Batra** 7:16 PM: the risk here is that they can see who we go in with
- **Arnav Batra** 7:17 PM: so it's possible they tip others off
- **Arnav Batra** 7:17 PM: that's the unfortunate part of being in with people that may not gaf
- **karmanyaah** 7:17 PM: thats not advantageous for them
- **Arnav Batra** 7:17 PM: true
- **karmanyaah** 7:17 PM: other ppl losing money is good
- **karmanyaah** 7:17 PM: since they will go up more ranks
- **Arnav Batra** 7:17 PM: but not everyone plays according to rational self interest
- **karmanyaah** 7:17 PM: no i mean
- **karmanyaah** 7:17 PM: oh
- **karmanyaah** 7:17 PM: ig
- **karmanyaah** 7:17 PM: makes sense
- **Arnav Batra** 7:17 PM: tbh worth ignoring tho
- **Arnav Batra** 7:18 PM: because if we got rid of rational self interest there's nothing to base our game theory off of
- **karmanyaah** 7:18 PM: ok do u want to upload binaries?
- **karmanyaah** 7:19 PM: for ppl who have responded
- **karmanyaah** 7:19 PM: so at least we have smth going
- **karmanyaah** 7:19 PM: and as more ppl respond we can update
- **Arnav Batra** 7:20 PM: sure
- **Arnav Batra** 7:20 PM: are we cool with not having any links defined in the wasm / only having a couple people? for the ones where there aren't 4 people our bid is already lower than the existing bids
- **karmanyaah** 7:21 PM: oh ig no ponit submitting if its lower than current
- **karmanyaah** 7:22 PM: im ngl
- **karmanyaah** 7:22 PM: in hindsight
- **karmanyaah** 7:22 PM: i would've had us paying fewer credits
- **karmanyaah** 7:22 PM: to make hosting be seen as a 'burden'
- **karmanyaah** 7:22 PM: because free hosting is a lil sus lmao
- **Arnav Batra** 7:22 PM: I think people would see through that
- **Arnav Batra** 7:23 PM: since it doesn't have a performance drawback to us
- **karmanyaah** 7:23 PM: yeah but like
- **karmanyaah** 7:23 PM: a visible scam
- **karmanyaah** 7:23 PM: would make them avoid thinking about the invisible scam
- **karmanyaah** 7:23 PM: and if its small enough
- **karmanyaah** 7:23 PM: they might be willing to ignore
- **Arnav Batra** 7:23 PM: yeah fair
- **karmanyaah** 7:23 PM: spatulameow responded
- **karmanyaah** 7:23 PM: btw w2 and w3
- **Arnav Batra** 7:24 PM: ok rebuilding
- **karmanyaah** 7:34 PM: "Arnav’s files also explicitly promise no later payments,"
- **karmanyaah** 7:34 PM: thats crazy
- **karmanyaah** 7:34 PM: they might see thru that
- **Arnav Batra** 7:35 PM: oh rly
- **Arnav Batra** 7:35 PM: i didn't realize it said that
- **Arnav Batra** 7:36 PM: dropping that sentence
- **Arnav Batra** 7:36 PM: does anything else look weird before I submit?
- **karmanyaah** 7:37 PM: no its good
- **Arnav Batra** 7:39 PM: ok sending
- **Arnav Batra** 7:42 PM: should I submit both west and east if possible @karmanyaah
- **Arnav Batra** 7:43 PM: and w4 we only have one partner, so should I up our per-person amount or just avoid until we get people
- **Arnav Batra** 7:43 PM: sent 1 and 3 so far
- **karmanyaah** 7:45 PM: yeah
- **karmanyaah** 7:45 PM: if we can get both then we should
- **karmanyaah** 7:45 PM: i think up the per person to total 100?
- **karmanyaah** 7:45 PM: idk
- **Arnav Batra** 7:46 PM: yeah I can do that
- **Arnav Batra** 7:48 PM: however we have overlap between the people in the west and in the esat
- **karmanyaah** 7:48 PM: should include both right
- **karmanyaah** 7:48 PM: since even on second cache the benefit is $108
- **Arnav Batra** 7:48 PM: yeah true
- **Arnav Batra** 7:48 PM: it doesn't hurt anyone
- **Arnav Batra** 7:49 PM: ok submitted all the reasonable ones
- **Arnav Batra** 7:49 PM: sanity check what it says on the website?
- **karmanyaah** 7:50 PM: bevo baddies
- **karmanyaah** 7:50 PM: respd
- **karmanyaah** 7:50 PM: lol
- **Arnav Batra** 7:50 PM: yup updating lmao
- **karmanyaah** 7:53 PM: i woudl leave the old one up btw
- **karmanyaah** 7:53 PM: no reason to withdraw
- **karmanyaah** 7:53 PM: since if the ppl dont resp
- **karmanyaah** 7:53 PM: for whatever reason
- **karmanyaah** 7:53 PM: we have some signed bid in at least
- **Arnav Batra** 7:56 PM: yeah sg
- **Arnav Batra** 7:57 PM: ok @karmanyaah going to meeting
- **Arnav Batra** 7:57 PM: your ship gang
- **karmanyaah** 7:57 PM: got it 🫡
- **Arnav Batra** 9:13 PM: How'd it go?
- **karmanyaah** 9:15 PM: good haul
- **karmanyaah** 9:16 PM: got some repair crews
- **karmanyaah** 9:16 PM: 5 content caches
- **karmanyaah** 9:18 PM: need to figure out when we start doing shady business
- **karmanyaah** 9:18 PM: immediately might not be the best move
- **karmanyaah** 9:18 PM: we should think it through
- **Arnav Batra** 9:20 PM: Fuck yeah
- **Arnav Batra** 9:20 PM: Shared caches?
- **Arnav Batra** 9:21 PM: I agree. Caches are ours in perpetuity now right
- **karmanyaah** 9:21 PM: yup
- **Arnav Batra** 9:22 PM: Well done dude
- **karmanyaah** 9:30 PM: Do u want to come to sankalp
- **Arnav Batra** 9:30 PM: Fuck I'm at pizza press
- **Arnav Batra** 9:30 PM: Next time
- **karmanyaah** 9:30 PM: Second round of appetizers
- **Arnav Batra** 9:31 PM: Oh shi
- **karmanyaah** 9:31 PM: Think about the chicken tikka
- **Arnav Batra** 9:31 PM: Fuuuuuck
- **Arnav Batra** 9:31 PM: No I have to have strength
- **Arnav Batra** 9:31 PM: Next time
- **karmanyaah** 9:33 PM: No strength
- **karmanyaah** 9:33 PM: Think about how you'll leave this place in a yr
- **karmanyaah** 9:34 PM: And all yh friends u made along the way
- **Arnav Batra** 9:34 PM: My wonderful friends will go to sankalp again right
- **Arnav Batra** 9:35 PM: If u had caught me 15m earlier I would have gone
- **Arnav Batra** 9:35 PM: But alas I have already spent 13 bucks
- **Arnav Batra** 11:07 PM: "123455, Toyotathon and Rapid Otters (ranks 1–3) pooled with jknetwork at IXP 5." -- on W4
- **Arnav Batra** 11:07 PM: this is scary
- **karmanyaah** 11:39 PM: wait wdym
- **Arnav Batra** 11:40 PM: the first two are extremely strong in w4
- **Arnav Batra** 11:40 PM: if they also went in on a shared cache, I could see them doing something similar to what we are trying
- **karmanyaah** 11:40 PM: what does pooled mean
- **karmanyaah** 11:40 PM: oh
- **karmanyaah** 11:40 PM: i see
- **Arnav Batra** 11:40 PM: it's still localized so not as impactful as a cross world link
- **Arnav Batra** 11:41 PM: but still we should pay close attention as much as possible to things like the first two's revenues going up in conjunction with the last two's revenue going down
- **karmanyaah** 11:54 PM: i think cross world is gonna become commoditized
- **Arnav Batra** 11:54 PM: yep
- **karmanyaah** 11:54 PM: we should negotiate more
- **Arnav Batra** 11:54 PM: I agree, get a better rate
- **Arnav Batra** 11:55 PM: we also have bargaining power on w2 because we also split with red bull
- **Arnav Batra** 11:55 PM: with having a shared cache in every world, we also have more margin to play with since we aren't losing as much to tier 1
- **Arnav Batra** 11:56 PM: we should play on the fact that we don't rely on cross world very much
- **Arnav Batra** 11:56 PM: repair crew we can use to make transit deals with neighboring sectors
- **Arnav Batra** 11:56 PM: we're lowk at a position where we should think hard about our niche

## Thursday, November 19, 2026

- **Arnav Batra** 11:04 AM: I'm in meetings until like 7 today, can work afterwards on r4
- **Arnav Batra** 11:04 AM: Thankfully not as much stuff is expiring this round
- **karmanyaah** 3:30 PM: is there a disadvantage to sending it now and then not sending it later? like some people might out us
- **karmanyaah** 3:30 PM: but that applies in subsequent rounds regardless
- **Arnav Batra** 3:31 PM: true, but if we do it in the same round we reduce the probability of them talking
- **karmanyaah** 3:31 PM: yeah
- **karmanyaah** 3:31 PM: lets do it next round then
- **Arnav Batra** 3:31 PM: ok sg
- **karmanyaah** 3:32 PM: im gonna install the devices rn
- **Arnav Batra** 3:32 PM: ok sg
- **Arnav Batra** 3:32 PM: pulling agreement state
- **karmanyaah** 3:33 PM: what ru saying
- **Arnav Batra** 3:33 PM: since r1 is not included, we're probably doing a little worse than reported
- **karmanyaah** 3:33 PM: prob yeah
- **Arnav Batra** 3:34 PM: let's also install interconnect
- **Arnav Batra** 3:34 PM: I think we can move them?
- **karmanyaah** 3:34 PM: we can but with who
- **Arnav Batra** 3:34 PM: lemme look
- **karmanyaah** 3:34 PM: 12345?
- **karmanyaah** 3:34 PM: they wanted us to transit
- **karmanyaah** 3:34 PM: cross world link
- **karmanyaah** 3:34 PM: also we should start selling that stuff
- **karmanyaah** 3:34 PM: but idk what the money arrangement will be
- **Arnav Batra** 3:34 PM: Yeah absolutely
- **karmanyaah** 3:35 PM: cuz it needs to be higher
- **Arnav Batra** 3:35 PM: we should really get close to market value
- **Arnav Batra** 3:35 PM: people are scared to push price
- **Arnav Batra** 3:35 PM: I think everyone knows it's undervalued
- **Arnav Batra** 3:37 PM: did u get an answer on the ed questions you put out?
- **Arnav Batra** 3:39 PM: get fable 5.2 on this shit
- **Arnav Batra** 3:40 PM: dog walk everyone
- **karmanyaah** 3:40 PM

  ![1222_1796943626964_64.png](media/1222_1796943626964_64.png)
- **Arnav Batra** 3:41 PM: nice
- **karmanyaah** 3:41 PM: no i havent
- **karmanyaah** 3:41 PM: but most of them have assumptions
- **karmanyaah** 3:41 PM: i should've posted as an explicit question not a follow up
- **Arnav Batra** 3:41 PM: yeah that tracks
- **karmanyaah** 3:41 PM: he might not have seen it
- **karmanyaah** 3:42 PM: but its too late anyway
- **Arnav Batra** 4:09 PM: I want to ask if we can get this banner toggleable but I don't want to rat on myself for not paying attention during class 😭

  ![1230_1796943628046_65.png](media/1230_1796943628046_65.png)
- **karmanyaah** 4:13 PM

  ![1231_1796943629229_66.png](media/1231_1796943629229_66.png)
- **karmanyaah** 4:13 PM: if we sell at 85 it will still profit on average
- **karmanyaah** 4:13 PM: which simplifies our job a lot
- **karmanyaah** 4:13 PM: ^ above numbers are at 80
- **Arnav Batra** 4:13 PM: for interconnect -> cross world link owned by 123 or rb?
- **Arnav Batra** 4:16 PM: we should try to sell to sector 0 in w2
- **Arnav Batra** 4:16 PM: using our interconnect
- **karmanyaah** 4:17 PM: ya
- **karmanyaah** 4:17 PM: but do you mean private interconnect
- **karmanyaah** 4:17 PM: cuz thats one person
- **Arnav Batra** 4:17 PM: yeah
- **karmanyaah** 4:17 PM: not the whole sector
- **Arnav Batra** 4:17 PM: ah yeah I mean target someone
- **Arnav Batra** 4:18 PM: i mean in any case neighboring sectors are the only place this is useful
- **Arnav Batra** 4:18 PM: so we would want to choose the neighboring sector that is not incident to the IXP with the cross-world link
- **Arnav Batra** 4:22 PM: that way we give them a service they don't have the chance of having (except through another auction)
- **Arnav Batra** 4:22 PM: also with the number of cross world links that are in play right now, we can really play them against each other
- **karmanyaah** 4:23 PM

  ![1248_1796943630925_67.png](media/1248_1796943630925_67.png)
- **karmanyaah** 4:23 PM

  ![1249_1796943632759_68.png](media/1249_1796943632759_68.png)
- **karmanyaah** 4:23 PM: all specifically w2 btw
- **Arnav Batra** 4:25 PM: yeah this makes sense
- **Arnav Batra** 4:25 PM: so sell transit over 123455 and target non-trading traffic from our transit customers
- **karmanyaah** 4:26 PM: let me ask them what as's they offer
- **karmanyaah** 4:26 PM: and then we can leave redbull
- **Arnav Batra** 4:26 PM: yeah sounds good
- **Arnav Batra** 4:27 PM: may have talked about this before, but we can also offer an interconnect to a neighbor that has the increased hub-hub bandwidth and market it as "hey you can transit to us over this and market this high-bandwidth link to our sector to your customers:"
- **Arnav Batra** 4:27 PM: like make use of our hub-hub spine
- **Arnav Batra** 4:29 PM: we gotta be careful with shenanigans
- **Arnav Batra** 4:29 PM: they can air our shit out
- **karmanyaah** 4:29 PM: yeah but the advantage of the strategy is it doesn't rely on obscurity
- **Arnav Batra** 4:29 PM: yeah
- **karmanyaah** 4:29 PM: they have two choices to accept or not accept
- **karmanyaah** 4:30 PM: and they save money from it
- **Arnav Batra** 4:30 PM: true
- **karmanyaah** 4:30 PM: ig the price can be negotiated
- **karmanyaah** 4:30 PM: but they are losing money
- **karmanyaah** 4:30 PM: the only thing that needs to be avoided is having a cartel
- **Arnav Batra** 4:30 PM: so shady deals that hold up even with everything out in the open
- **karmanyaah** 4:30 PM: that negotiates us down to 0
- **Arnav Batra** 4:30 PM: true
- **karmanyaah** 4:30 PM: or approximately so
- **Arnav Batra** 4:30 PM: cartel risk is high
- **Arnav Batra** 4:30 PM: since the other 3 know each other
- **karmanyaah** 4:31 PM: i mean hypothetically doing partial now partial later is that some of them will be happynot concerned
- **karmanyaah** 4:31 PM: and another strat would be boiling the frog
- **karmanyaah** 4:31 PM: with price hikes per round
- **karmanyaah** 4:32 PM: start out w/ 10 bucks
- **karmanyaah** 4:32 PM: work ur way up to 80ish
- **karmanyaah** 4:32 PM: i imagine most ppl wont be opposed to like 10 bucks
- **karmanyaah** 4:32 PM: or .05 per mbit
- **Arnav Batra** 4:33 PM: nah fuck it 1.49 off the rip
- **Arnav Batra** 4:33 PM: fuck em
- **Arnav Batra** 4:33 PM: start at .15 I think
- **Arnav Batra** 4:33 PM: very very little compared to what others have been offering
- **karmanyaah** 4:35 PM: yeah thats 20 bucks
- **karmanyaah** 4:35 PM: that works
- **karmanyaah** 4:35 PM: but also
- **karmanyaah** 4:35 PM: it may show weakness
- **karmanyaah** 4:35 PM: there's no right answer here
- **karmanyaah** 4:35 PM: and they might wanna renew the same agreement
- **Arnav Batra** 4:35 PM: I have a feeling they may oppose any sort of paid agreement
- **Arnav Batra** 4:35 PM: but idrc because we own
- **karmanyaah** 4:36 PM: it may end up being a game of chicken
- **Arnav Batra** 4:36 PM: should look at the expiration round of our existing agreements because we need to make the option "pay or you don't get shit"
- **karmanyaah** 4:36 PM: where we offer a paid, they offer an unpaid
- **karmanyaah** 4:36 PM: and then one of the two has to sign otherwise both get run over
- **Arnav Batra** 4:36 PM: true
- **Arnav Batra** 4:37 PM: our position is stronger so the intelligent move is to sign the paid
- **Arnav Batra** 4:37 PM: +Ev
- **karmanyaah** 4:37 PM: yeah but people are not rational
- **karmanyaah** 4:37 PM: but yeah it could be free w/ no cache
- **karmanyaah** 4:37 PM: and paid w/ cache
- **Arnav Batra** 4:37 PM: fuck em we don't get any benefit from peering with them
- **karmanyaah** 4:37 PM: actually yeah
- **karmanyaah** 4:37 PM: this solves it
- **karmanyaah** 4:38 PM: if its a peer then we dont let them route to the cache
- **Arnav Batra** 4:38 PM: in that case what stops us from just gouging initially
- **karmanyaah** 4:38 PM: yeah
- **Arnav Batra** 4:38 PM: if we have them by the neck anyway there's no point to maintaining diplomacy
- **Arnav Batra** 4:38 PM: other than them airing us out
- **karmanyaah** 4:38 PM: lets do 75
- **karmanyaah** 4:38 PM: or 85
- **Arnav Batra** 6:58 PM: Omw
- **karmanyaah** 7:50 PM: karmanyaah: backup buy/sell, sell transit, sell cache
  arnav: buy transit, peering, build switch at 9:50
- **Arnav Batra** 7:54 PM: ACKNOWLEDGED
- **Arnav Batra** 7:54 PM: THANK YOU FOR YOUR ATTENTION TO THIS MATTER
- **karmanyaah** 8:46 PM
  - file: [1317_1796943636258_70.wasm](media/1317_1796943636258_70.wasm)
  - file: [1317_1796943638300_71.wasm](media/1317_1796943638300_71.wasm)
  - file: [1317_1796943639984_72.wasm](media/1317_1796943639984_72.wasm)
  - file: [1317_1796943641462_73.wasm](media/1317_1796943641462_73.wasm)
  - file: [1317_1796943643096_74.wasm](media/1317_1796943643096_74.wasm)
  - file: [1317_1796943644424_75.wasm](media/1317_1796943644424_75.wasm)
  - file: [1317_1796943645859_76.wasm](media/1317_1796943645859_76.wasm)
  - file: [1317_1796943647084_77.wasm](media/1317_1796943647084_77.wasm)
- **Arnav Batra** 9:57 PM: submitted
- **Arnav Batra** 9:57 PM: lowk got iced out at the end but we did get some backup agreements
- **Arnav Batra** 11:16 PM: P6, doing ok in w34 but losing a lot of money to agreements in w12
- **karmanyaah** 11:20 PM: sad toyotathon took over tho
- **karmanyaah** 11:20 PM: but we haven't unveiled our secret weapon yet
- **Arnav Batra** 11:20 PM: yeah
- **Arnav Batra** 11:20 PM: we needs to short circuit the network champions deal in w1
- **Arnav Batra** 11:20 PM: that shit is losing us money. not sure how much we gained in traffic earnings from sending through there
- **Arnav Batra** 11:21 PM: operation "walk 'em down" (charging transit on the shared cache) will make us money, but we are imo bleeding too much for cross-link traffic.
- **karmanyaah** 11:23 PM: wait wtf
- **karmanyaah** 11:23 PM: $360
- **karmanyaah** 11:23 PM: how
- **karmanyaah** 11:24 PM: they have to be doing some route advertisement bs
- **Arnav Batra** 11:24 PM: yeah
- **Arnav Batra** 11:24 PM: does the switch have the ability to explicitly not accept traffic over a link
- **karmanyaah** 11:25 PM: looking to see if this is rx or tx
- **Arnav Batra** 11:26 PM: yup pulling money breakdown through that link
- **karmanyaah** 11:27 PM
- **karmanyaah** 11:28 PM: supposedly nch is profitable
- **Arnav Batra** 11:28 PM: nch?
- **karmanyaah** 11:28 PM: the agreement
- **karmanyaah** 11:28 PM: in w1
- **karmanyaah** 11:28 PM: the weird part is our tier 1 fee dindn't go down?
- **Arnav Batra** 11:28 PM: yeah that shit is weird
- **karmanyaah** 11:30 PM

  ![1342_1796943649626_79.png](media/1342_1796943649626_79.png)
- **Arnav Batra** 11:33 PM: huge cost with not a lot of margin

  ![1343_1796943650878_80.png](media/1343_1796943650878_80.png)
- **karmanyaah** 11:54 PM: need to keep this in mind when pricing:

  ![1344_1796943651956_81.png](media/1344_1796943651956_81.png)
- **Arnav Batra** 11:59 PM: gotcha

## Saturday, November 28, 2026

- **Arnav Batra** 6:08 PM: Happy break
- **Arnav Batra** 6:08 PM: Let's clown on some people

## Sunday, November 29, 2026

- **Arnav Batra** 5:53 PM: @karmanyaah wanna hang tmrw and set up some predatory shit
- **karmanyaah** 5:55 PM: Hi yes
- **karmanyaah** 5:55 PM: Down any time tmrw
- **Arnav Batra** 6:24 PM: fire me too
- **Arnav Batra** 6:24 PM: morning?
- **karmanyaah** 9:30 PM: Yeah do you want to do 12-3
- **karmanyaah** 9:30 PM: Or after 7
- **Arnav Batra** 9:30 PM: I'm down for 12-3
- **Arnav Batra** 9:30 PM: actually lowk are you down for both or just night
- **Arnav Batra** 9:31 PM: just because people tend to be more active in the night
- **karmanyaah** 9:34 PM: I could but do you want to do async at night? Just accepting/negotiating/rejecting because I have a lot of other things to do
- **Arnav Batra** 9:34 PM: yeah sure thing

## Monday, November 30, 2026

- **karmanyaah** 11:45 AM: Pcl?
- **karmanyaah** 11:45 AM: Or where do u want to meet
- **Arnav Batra** 11:45 AM: Yeah sg
- **karmanyaah** 11:45 AM: I'm grabbing food
- **Arnav Batra** 11:46 AM: I'm getting out of bed rn 💀
- **Arnav Batra** 11:56 AM: Ok otw
- **karmanyaah** 12:06 PM: Go straight into pcl and call
- **karmanyaah** 12:06 PM: I have a seat on the 2nd flor
- **Arnav Batra** 12:06 PM: Kk
- **Arnav Batra** 12:17 PM: Ok wya
- **karmanyaah** 12:17 PM: one sec
- **karmanyaah** 12:43 PM: - [ ] jknetwork loop
- **Arnav Batra** 12:43 PM: - [] LAN Lords agreement
- **karmanyaah** 12:57 PM: - [ ] cache access shenanigan
- **karmanyaah** 1:34 PM: sent them the msg on what to fix in their switch, dealing with agreement later
- **karmanyaah** 1:40 PM: Hey! Here's what we can offer next round. W1: transit at $0.50/Mb, or $0.90/Mb including our routes across the ring (caps $100 / $300 a round), billed only above 80 Mb a round between us (what peering already carries), shared cache at IXP 1 included; or cache access only: the cache at IXP 1 saves you ~$180 a round in Tier-1 fees, for up to $90 a round. W4: free peering. All on top of any peering we already have, and our switch only sends cache traffic to teams with transit or cache access. Text me by 9 PM CT with what you want and we'll send the agreements right after.
- **karmanyaah** 2:04 PM: w3_jknetwork_buys_from_jal_v2.rs\
- **karmanyaah** 2:33 PM: Hey! Heads up on the shared cache in W1 (IXP 1): starting next round, the cache only serves teams with a cache access or transit agreement with us. The joint bid bought the hardware; running it and carrying its traffic to your homes is a separate service.
  It still works out for you: the cache saves you ~$180 a round in Tier-1 fees, and cache access costs at most $90 a round, less if our traffic to you arrives late.
  
  Here's what we can offer next round:
  
  W1:
  - Transit: $0.50/Mb, cap $100 a round
    (the first 80 Mb a round between us stay free)
    Transit includes our shared cache at IXP 1
  - Or cache access only: up to $90 a round
  
  W3:
  - We'd like to buy transit over your link across the ring (it lands at our IXP 4). Wdyt about $0.50 per on-time Mb above 40 Mb a round (our peering), cap $150? You'd announce your full route table to us
  - And do you want us to forward your traffic too (to our sector and our neighbours)? We can fold that into the same deal
  
  All on top of the free peering we already have (that stays free).
  
  Text me by 9 PM CT with what you want and we'll send the agreements right after.
- **karmanyaah** 2:53 PM: Hey! Heads up on the shared cache in W2 (IXP 0 and IXP 7): starting next round, the cache only serves teams with a cache access or transit agreement with us. The joint bid bought the hardware; running it and carrying its traffic to your homes is a separate service.
  It still works out for you: the cache saves you ~$288 a round in Tier-1 fees, and cache access costs at most $144 a round, less if our traffic to you arrives late.
  
  Here's what we can offer next round:
  
  W2:
  - Transit: $0.50/Mb, cap $250 a round
    (the first 160 Mb a round between us stay free)
    Transit includes our shared caches at IXP 0 and IXP 7
  - Or cache access only: up to $144 a round
  
  All on top of the free peering we already have (that stays free).
  
  Text me by 9 PM CT with what you want and we'll send the agreements right after.
- **karmanyaah** 3:00 PM: Hey! Heads up on the shared caches in W2 (IXP 0 and IXP 7): starting next round, the caches only serve teams with a cache access or transit agreement with us. The joint bid bought the hardware; running it and carrying its traffic to your homes is a separate service.
  It still works out for you: the caches get your homes content they earn ~$192 a round on, and cache access costs at most $144 a round, less if our traffic to you arrives late.
  
  Here's what we can offer next round:
  
  W2:
  - Near transit (incl. cache access): $0.50/Mb, cap $250 a round
  - Or full transit with our routes across the ring (incl. cache access): $0.85/Mb, cap $400 a round
    That reaches ~6 more teams across the ring: your homes earn ~$180 a round on that traffic (~180 Mb), and your companies earn more on top (Trading reaches more of the ring)
    (the first 160 Mb a round between us stay free)
  - Or cache access only: up to $144 a round
  
  All on top of the free peering we already have (that stays free).
  
  Text me by 9 PM CT with what you want and we'll send the agreements right after.
- **karmanyaah** 3:05 PM: Hey! Heads up on the shared caches in W2 (IXP 0 and IXP 7): from next round they only serve teams with cache access or transit with us (the joint bid bought the hardware; delivering its traffic is a separate service).
  The caches are worth about $192-288 to you; cache access is at most $144 (less if our traffic arrives late).
  
  Here's what we can offer next round:
  
  W2:
  - Near transit (incl. cache access): $0.50, cap $250
  - Or full transit with our routes across the ring (incl. cache access): $0.85, cap $400
    Reaches ~6 more teams across the ring: ~$180 more for your homes, plus company gains
    (first 160 Mb free)
  - Or cache access only: up to $144
  
  Our free peering stays as is.
  
  Open to negotiating up until 9 PM CT, then we'll send the agreements.
- **Arnav Batra** 3:17 PM: - Round 6[] -- Bring NCH lower under the argument that with better rates, we can sell their link to our transit customers which is mutually beneficial (assuming they have the bandwidth)
- **Arnav Batra** 3:28 PM: @karmanyaah 123455 responded btw
- **karmanyaah** 3:41 PM: let me resp
- **Arnav Batra** 3:41 PM: fye
- **karmanyaah** 3:43 PM: Re w3 link: We are happy to do .85. Can we resell the routes, or are they just for our AS?
  
  Re joint cache: yes, while the cache hardware is split between all teams equally, it is connected to our switch, and the TA has confirmed that selling access to it is a valid business strategy, even if this wasn't discussed at time of purchase. Hope you understand :)
- **karmanyaah** 3:44 PM: wdyt
- **karmanyaah** 3:45 PM: @arnav
- **Arnav Batra** 3:46 PM: yeah sg
- **Arnav Batra** 3:46 PM: but gotta address their 0.9 at 700 cap they mentiobned
- **karmanyaah** 3:46 PM: they said .85 after
- **karmanyaah** 3:46 PM: i think its fine since thats what they charge in other worlds
- **Arnav Batra** 3:47 PM: ah mb, thought it was w1 v w3
- **Arnav Batra** 3:47 PM: yeah sg
- **Arnav Batra** 3:47 PM: are you ok with me fibbing to claude 2
- **Arnav Batra** 3:48 PM: telling it that we have transit relationships in w3
- **Arnav Batra** 3:48 PM: to try and make it agree to 0.7
- **Arnav Batra** 3:48 PM: actually lowk no gonna take that out
- **Arnav Batra** 4:24 PM: ok they're willing to buy the lumped transti
- **Arnav Batra** 4:25 PM: but they mad asf lmao
- **karmanyaah** 4:31 PM: do we take 50
- **karmanyaah** 4:32 PM
- **Arnav Batra** 4:32 PM: looking
- **Arnav Batra** 4:32 PM: lmao they are all mad
- **Arnav Batra** 4:36 PM: sure, for now
- **Arnav Batra** 4:36 PM: only 1 round @karmanyaah for all of these
- **Arnav Batra** 8:37 PM: looks like we're getting some more interest
- **karmanyaah** 8:52 PM: i'll send burst lantenrs?
- **Arnav Batra** 8:53 PM: sg
- **Arnav Batra** 8:53 PM: is the issue with having a near-transit agreement over peering real?
- **Arnav Batra** 8:53 PM: intuitively seems like they would serve different purposes based on where the traffic is going
- **Arnav Batra** 8:53 PM: but this is bgp sooo
- **Arnav Batra** 8:56 PM: sending bmobile if you want to take a look
- **Arnav Batra** 8:58 PM: @karmanyaah sent bmobile
- **karmanyaah** 9:03 PM: i responded
- **Arnav Batra** 9:04 PM: ah yeah that's what I was thinking
- **Arnav Batra** 9:05 PM: same thing for rapid otters too
- **Arnav Batra** 9:05 PM: will send something similar
- **karmanyaah** 9:08 PM: sent
- **Arnav Batra** 9:08 PM: beat me, thanks
- **karmanyaah** 9:11 PM: doing packet lanterns
- **Arnav Batra** 9:18 PM: sending out 123455's W3 transit agreement
- **Arnav Batra** 9:18 PM: where we buy at 0.85 for up to 800
- **karmanyaah** 9:23 PM: interesting

  ![1424_1796943657772_85.png](media/1424_1796943657772_85.png)
- **Arnav Batra** 9:24 PM: hmm yeah
- **karmanyaah** 9:24 PM: im js gonan send it out
- **karmanyaah** 9:24 PM: and spend the rest of the time testing the switch
- **Arnav Batra** 9:24 PM: yeah sg
- **Arnav Batra** 9:24 PM: we can gouge more next round
- **Arnav Batra** 9:25 PM: sg?
- **karmanyaah** 9:25 PM
- **karmanyaah** 9:25 PM: what r they saying
- **karmanyaah** 9:25 PM: im confused
- **Arnav Batra** 9:25 PM: as in they'll buy either near transit at 160mb free or cache only at 70
- **Arnav Batra** 9:26 PM: the two options you gave them with the numbers adjusted
- **Arnav Batra** 9:26 PM: lowk i wonder if this will mean that we get charged for traffic that we previously got for free over peering
- **karmanyaah** 9:26 PM: can u do w/ a free cap? see how much is theirs
- **Arnav Batra** 9:26 PM: yeah
- **karmanyaah** 9:27 PM: ah
- **karmanyaah** 9:28 PM: can u look at this
- **Arnav Batra** 9:28 PM: yeah sure
- **karmanyaah** 9:31 PM: im gonna sign the lan lords
- **karmanyaah** 9:31 PM: w4 cross world
- **Arnav Batra** 9:31 PM: kk
- **karmanyaah** 9:32 PM: main thing is testing now
- **karmanyaah** 9:32 PM: can u
- **karmanyaah** 9:32 PM: pester the ppl who have cache
- **karmanyaah** 9:32 PM: but we dont have an agreement yet with
- **karmanyaah** 9:32 PM: can u send them a cache agreement only on top of free peering?
- **Arnav Batra** 9:33 PM: yeah sure, using our normal numbers?
- **Arnav Batra** 9:33 PM: so just cache access, no near transit
- **karmanyaah** 9:33 PM: yeah i guess
- **karmanyaah** 9:33 PM: maybe u could do both?
- **karmanyaah** 9:34 PM: and see which they sign?
- **karmanyaah** 9:34 PM: idk
- **karmanyaah** 9:34 PM: if they sign both and pay us double w/o reading its on them
- **Arnav Batra** 9:34 PM: yeah sure
- **karmanyaah** 9:34 PM: as long as it says dont sign both in the description?
- **Arnav Batra** 9:36 PM: yeah I can add that
- **Arnav Batra** 9:45 PM: hold on the others we sent the message to don't own the cache with us, so they can't benefit from us selling that traffic I think
- **Arnav Batra** 9:45 PM: it's just for the people that chipped in to buy
- **Arnav Batra** 9:45 PM: @karmanyaah
- **karmanyaah** 9:45 PM: yeah
- **karmanyaah** 9:45 PM: its only the cache owners
- **Arnav Batra** 9:46 PM: yeah so everyone that owns has already responded
- **Arnav Batra** 9:46 PM: so there's no more cache-related agreements that need to be resolved beyond the ones that are already outstanding
- **karmanyaah** 9:47 PM

  ![1467_1796943661858_88.png](media/1467_1796943661858_88.png)
- **karmanyaah** 9:47 PM: i pushed this update
- **karmanyaah** 9:47 PM: bevo baddies
- **karmanyaah** 9:48 PM: signing 123455
- **Arnav Batra** 9:48 PM: oh shit I'm sorry, I misunderstood
- **Arnav Batra** 9:49 PM: I thought you meant the folks that you pinged but we didn't buy a cache with
- **Arnav Batra** 9:49 PM: nvm
- **karmanyaah** 9:52 PM: im uplaoding the switch
- **Arnav Batra** 9:52 PM: kk
- **karmanyaah** 9:52 PM: i accepted a few agreemnets
- **Arnav Batra** 9:52 PM: pushing the agreement for bevo baddies
- **karmanyaah** 9:53 PM: lowkey may be too late
- **karmanyaah** 9:53 PM: im uploading the switch now
- **Arnav Batra** 9:53 PM: yeah I'll hold off
- **Arnav Batra** 9:53 PM: rebuilding the switch now will be hard
- **karmanyaah** 9:59 PM: ok we should be good fingers crossed
- **karmanyaah** 9:59 PM: now merging and pushing all the tests
- **Arnav Batra** 9:59 PM: lfg
- **Arnav Batra** 10:31 PM: p5 so far
- **Arnav Batra** 10:31 PM: will dig into the logs tomorrw
- **karmanyaah** 10:32 PM: omg
- **Arnav Batra** 10:37 PM: we're beating rapid otters in all worlds except w1

## Tuesday, December 1, 2026

- **Arnav Batra** 7:20 PM: declined the ROT renewal in W4 where we were paying money for traffic between our ASes
- **Arnav Batra** 7:21 PM: looking at the traffic patterns, it seems like we're also exposing routes to our peers to our providers
- **Arnav Batra** 7:22 PM: so ROT is able to send to BMobile

  ![1510_1796943663277_89.png](media/1510_1796943663277_89.png)
- **Arnav Batra** 7:56 PM: are we tracking this?

  ![1511_1796943664718_90.png](media/1511_1796943664718_90.png)
- **Arnav Batra** 8:05 PM: should do smth similar as 123455 where we just decline peering and keep transit. Probably also ask for a free cap
- **Arnav Batra** 8:25 PM: also there are no more auctions after the one that closes on thursday so we gotta spend like crazy

## Wednesday, December 2, 2026

- **Arnav Batra** 11:53 AM: @karmanyaah wanna work td?
- **karmanyaah** 12:03 PM: I low-key can't today
- **karmanyaah** 12:04 PM: Sorry :( I'll spend 30 mins to an hour seeing what we need to send out/reviewing ur suggestions during the afternoon
- **Arnav Batra** 12:04 PM: Nah you're good
- **Arnav Batra** 12:05 PM: We can probably keep stasis for td
- **karmanyaah** 5:14 PM: did this
- **Arnav Batra** 5:14 PM: Thanks
- **Arnav Batra** 5:15 PM: I think someone was also trying to negotiate a lower price for shared cache
- **Arnav Batra** 5:15 PM: If u can get to it would be great but otherwise I can later
- **karmanyaah** 5:17 PM: lets js not respond to them imho
- **Arnav Batra** 5:17 PM: I agree
- **Arnav Batra** 5:18 PM: Especially since we want to push everyone else soon
- **karmanyaah** 5:23 PM: im gonna try signing gpt1 and see what happens
- **Arnav Batra** 5:23 PM: Is it just for 1 round?
- **karmanyaah** 5:24 PM: good ponit let me make sure
- **karmanyaah** 5:24 PM: yeah
- **Arnav Batra** 5:24 PM: Eh fuck it
- **karmanyaah** 5:24 PM: omg network is back
- **karmanyaah** 5:24 PM: no way
- **karmanyaah** 5:24 PM: no fucking way
- **Arnav Batra** 5:24 PM: NO WAY
- **Arnav Batra** 5:24 PM: Did the accept our peering arrangements
- **karmanyaah** 5:24 PM: insane w1 aura boost
- **karmanyaah** 5:24 PM: yeah
- **Arnav Batra** 5:24 PM: No way
- **Arnav Batra** 5:25 PM: We can be competitive now
- **Arnav Batra** 5:36 PM: Did they accept in w2 too
- **karmanyaah** 5:36 PM: resent these just inc ase they sign

  ![1544_1796943666039_91.png](media/1544_1796943666039_91.png)
- **karmanyaah** 5:36 PM: no they didn't for some absurd reason
- **karmanyaah** 5:36 PM: ru available to rebuild the switch at 9:50
- **Arnav Batra** 5:37 PM: Yeah I can
- **karmanyaah** 5:37 PM: and potentailly before that withdraw renewals for peerings if any of these guys sign transit
- **karmanyaah** 5:37 PM: to avoid the same route issue
- **karmanyaah** 5:37 PM: thanks
- **Arnav Batra** 5:37 PM: Yeah sg
- **Arnav Batra** 5:37 PM: Anything else you want me to do?
- **karmanyaah** 5:37 PM: no i'll send u the list of stuff i did in a sec
- **Arnav Batra** 5:37 PM: Ok sg
- **karmanyaah** 5:37 PM: and what i didn't u can investigaeg
- **karmanyaah** 5:40 PM: this is me https://edstem.org/us/courses/102831/discussion/8578606?comment=19881480
- **karmanyaah** 5:52 PM: this file contains some stuff u could do if u have time (esp worth investigating is how much we are paying in transit and losing, bc some agreements dont have an on time clause), and what i did today.  a4-notes/round-6-open-items.md  (pushed)
- **karmanyaah** 5:53 PM: but most important is to bulid switch at 9:50
- **Arnav Batra** 5:54 PM: Yup sg
- **Arnav Batra** 9:19 PM: the cockroaches at BMobile stopped renewing our cache agreement with them lmao
- **Arnav Batra** 9:19 PM: gonna try to force them into somehting
- **karmanyaah** 9:19 PM: Don't take lower than 50c
- **karmanyaah** 9:20 PM: To have leverage for the fufute
- **karmanyaah** 9:20 PM: Future
- **Arnav Batra** 9:20 PM: yup
- **karmanyaah** 9:20 PM: Even if it's 0 this round
- **Arnav Batra** 9:20 PM: I'll reoffer 0.5 with explanation
- **Arnav Batra** 9:26 PM: they want cache access
- **Arnav Batra** 9:27 PM: for 75, gonna try to get them for 85 since our cap was 90 that we offered
- **Arnav Batra** 9:56 PM: uploaded a switch
- **Arnav Batra** 9:56 PM: they signed a 1-round $85 deal
- **Arnav Batra** 9:58 PM: so we still get money but have the room to renegotiate later for a per-MB rate
- **Arnav Batra** 10:18 PM: we're up to P4
- **Arnav Batra** 10:24 PM: now that network's playing, maybe it's worth going in with them on a microwave link since they don't really know the intricacies of ownership
- **Arnav Batra** 10:24 PM: and then we can lowball people away from the other big people in w1 and w2
- **Arnav Batra** 10:25 PM: we got a lot of money from agreements this round that reasonably will not be renewed in the future
- **Arnav Batra** 11:05 PM: We drained 400 bucks from network
- **Arnav Batra** 11:05 PM: Check out all the agreements, they're hilarious
- **karmanyaah** 11:05 PM: Going to my laptop in 10 mins
- **Arnav Batra** 11:06 PM: Kk sg

## Thursday, December 3, 2026

- **Arnav Batra** 12:11 AM: pushed some stuff to round-6-findings.md
- **Arnav Batra** 12:03 PM: are you free to submit auction bids today? I'm out starting at 7
- **karmanyaah** 12:20 PM: Yeah I got u
- **karmanyaah** 12:20 PM: Let me see if I need any group agreements rn
- **karmanyaah** 12:21 PM: Sorry for disappearing I had a side quest pop up rip
- **Arnav Batra** 12:38 PM: no you're good
- **karmanyaah** 1:40 PM

  ![1588_1796943667303_92.png](media/1588_1796943667303_92.png)
- **karmanyaah** 2:26 PM: when we are forwarding ppls transit over expensive links
- **karmanyaah** 2:26 PM: if they dont have an on time clause
- **karmanyaah** 2:26 PM: lets drop like 30%
- **karmanyaah** 2:27 PM: we can blame it on upstream if they ever notice
- **Arnav Batra** 2:27 PM: Yeah fs
- **Arnav Batra** 2:27 PM: I also asked nch if they can reduce rate
- **Arnav Batra** 3:51 PM: I got fried on q7
- **karmanyaah** 3:51 PM: yeah me too the graph coloring was cooked
- **Arnav Batra** 3:51 PM

  ![1603_1796943670478_94.png](media/1603_1796943670478_94.png)
- **Arnav Batra** 3:51 PM: I also got fried on the math
- **Arnav Batra** 3:53 PM: i really really hope that network doesn't start giving a shit
- **Arnav Batra** 3:58 PM: instead I walked to the bat bridge
- **karmanyaah** 3:59 PM: lol nice
- **Arnav Batra** 4:04 PM: @karmanyaah did you send ritul the name change request
- **karmanyaah** 4:04 PM: should i
- **karmanyaah** 4:05 PM: i feel like its iconic no
- **karmanyaah** 4:05 PM: it feels a little late
- **Arnav Batra** 4:05 PM: lowk not as funny if it's situlratish
- **karmanyaah** 4:05 PM: ya
- **Arnav Batra** 4:05 PM: ok we keep
- **karmanyaah** 4:05 PM: i'll tell him in person
- **karmanyaah** 4:05 PM: that its fine
- **Arnav Batra** 4:06 PM: after round 9
- **Arnav Batra** 4:06 PM: shot 4 shot
- **Arnav Batra** 4:06 PM: 1 shot for every dollar earned
- **Arnav Batra** 4:09 PM: for the shared cache stuff
- **Arnav Batra** 4:11 PM: pull down chat messages and check who always responds at the same time
- **Arnav Batra** 4:11 PM: see if there's a 40m window that always overlaps
- **Arnav Batra** 4:15 PM: Let's get him
- **Arnav Batra** 4:16 PM: if we dump network's stuff our company money also goes uyp
- **Arnav Batra** 4:16 PM: or any of our sectormates
- **karmanyaah** 4:16 PM: ya
- **karmanyaah** 4:16 PM: good point
- **karmanyaah** 4:16 PM: did u read the r6 strat doc
- **Arnav Batra** 4:16 PM: things are gonna get really dirty these last three rounds
- **Arnav Batra** 4:16 PM: not fully
- **Arnav Batra** 4:16 PM: did you
- **karmanyaah** 4:16 PM: i read the strats
- **karmanyaah** 4:19 PM: use the ledger for buying
- **Arnav Batra** 4:19 PM: yes
- **karmanyaah** 4:19 PM: an agent can auto analyze
- **karmanyaah** 4:19 PM: who's peered or transited
- **karmanyaah** 4:20 PM: and the hit rate should be high on average
- **Arnav Batra** 4:20 PM: can construct a likelihood of relationship type
- **karmanyaah** 4:20 PM: since 85% deals r free peering
- **Arnav Batra** 4:20 PM: hmm yeah
- **karmanyaah** 4:20 PM: need to cap nch
- **Arnav Batra** 4:21 PM: yeah
- **Arnav Batra** 4:21 PM: let's pressure them
- **Arnav Batra** 4:21 PM: we gave them a lot of money, can threaten not resigning based on margins if they don't 1) reduce our rate or 2) cap
- **Arnav Batra** 4:21 PM: ideally 1
- **Arnav Batra** 4:21 PM: expiry this round
- **Arnav Batra** 4:21 PM: so before friday
- **karmanyaah** 4:21 PM: oh lowkey havent looked at harness updates yet at all
- **Arnav Batra** 4:22 PM: ah shit can u take care of that tn
- **Arnav Batra** 4:22 PM: if possible
- **karmanyaah** 4:29 PM: is m3 us
- **Arnav Batra** 4:29 PM: no that's an AI
- **Arnav Batra** 4:29 PM: I think this was all AIs
- **karmanyaah** 4:29 PM: ohhhh
- **karmanyaah** 4:29 PM: ok
- **karmanyaah** 4:29 PM: i thought bc keep base traffic free
- **Arnav Batra** 4:29 PM: yeah
- **Arnav Batra** 4:31 PM: SLOP TIME
- **Arnav Batra** 4:37 PM: we should also get an agent on an e2e thing
- **Arnav Batra** 4:37 PM: we sorta have it but the ledger is a big thing we're missing
- **Arnav Batra** 4:37 PM: let's talk afterwards about auction strategy
- **Arnav Batra** 5:25 PM: @karmanyaah ROT also set deadline of 6p btw
- **karmanyaah** 5:42 PM: looking
- **karmanyaah** 5:48 PM: r we worried about them scamming us back
- **karmanyaah** 5:49 PM: ig in w3 lets just take what we can get
- **karmanyaah** 5:49 PM: i'll go all in on the cable in w3
- **karmanyaah** 5:50 PM: and the other worlds lets be more nidepednetn
- **Arnav Batra** 5:50 PM: I am a bit worried about that
- **karmanyaah** 8:16 PM: got cooked rip
- **karmanyaah** 8:16 PM: three person bids took everything
- **karmanyaah** 8:16 PM: so didn't get anything in w2/4 :(
- **Arnav Batra** 8:27 PM: NOOO
- **Arnav Batra** 9:11 PM: Did we get anything for w1 w3
- **karmanyaah** 11:05 PM: ya will detail later

## Friday, December 4, 2026

- **Arnav Batra** 12:10 AM: What time tmrw? I can work in the evening
- **karmanyaah** 1:47 AM: do u want to work async in chunks? i can analyze/do counterfactual analysis and send out stuff like 2-4 and u could finalize agreements 8-10?
- **karmanyaah** 1:47 AM: wdyt cuz i'm volunteering till 8 then wanna go out lol
- **Arnav Batra** 7:52 AM: Fuck me too
- **Arnav Batra** 7:53 AM: Ok let's try that
- **Arnav Batra** 8:41 AM: I think jkn also rejected a cache renewal if you could look at that
- **Arnav Batra** 3:11 PM: ok lmk what state we end up in for tongiht
- **karmanyaah** 3:22 PM: ok im gonna wrap up can u look at my recent commits. it built a countrefactual simulator and ran it on each of the agreements we sennt but for now i just sent stuff off of vibes (to sell transit accross micrwave link)
- **karmanyaah** 3:30 PM: i have some agents cooking tho i'll set my computer up once i get to the volunteering place and then i'll let it cook in the bg
- **karmanyaah** 3:30 PM: and lyk when its done
- **Arnav Batra** 3:44 PM: yeah sg
- **karmanyaah** 5:23 PM: Ok its pushing
- **karmanyaah** 5:23 PM: Read a4 notes r7 status
- **karmanyaah** 5:23 PM: Plz
- **Arnav Batra** 5:23 PM: ok will do
- **Arnav Batra** 5:24 PM: got a tldr?
- **Arnav Batra** 5:24 PM: working on my grad class rn will get to it soon
- **Arnav Batra** 8:01 PM: Ok gonna work on this really soon
- **Arnav Batra** 9:00 PM: @karmanyaah are you comfortable with me dropping network's traffic
- **Arnav Batra** 9:02 PM: signed the gpt 1 agreement
- **Arnav Batra** 9:03 PM: positive EV and only for one round
- **Arnav Batra** 9:59 PM: very little activity today
- **Arnav Batra** 10:02 PM: Submitted switxh
- **Arnav Batra** 10:16 PM: P4 still

## Sunday, December 6, 2026

- **Arnav Batra** 12:05 AM: seems like we're also losing a lot of traffic inside of GPT1 for W2 and NCH for W3
- **Arnav Batra** 12:42 AM: @karmanyaah look at round-7-findings.md
- **Arnav Batra** 12:43 AM: There's a lot of stuff from this last round that deserves some attention now that we know what is happening to our traffic at all other ASes
- **Arnav Batra** 12:43 AM: did a CFA on the r7 data, very important that we use the findings to do r8 bc tldr we're leaking money
- **Arnav Batra** 4:54 PM: My sister has a band concert tmrw, can we swap roles? I can work in the morning if you can handle 8-10
- **karmanyaah** 4:55 PM: Yup down
- **Arnav Batra** 4:58 PM: Fye fye

## Monday, December 7, 2026

- **Arnav Batra** 2:52 PM: @karmanyaah working right now, pls lmk if there's new status from last night!
- **karmanyaah** 3:07 PM: hi sorry yes
- **karmanyaah** 3:07 PM: i briefly looked at it
- **karmanyaah** 3:07 PM: i think main thing was adding refund clauses anytime we are buying
- **karmanyaah** 3:08 PM: bc ppl r fucking us heavily
- **karmanyaah** 3:08 PM: like nch and gpt
- **karmanyaah** 3:08 PM: i pushed
- **karmanyaah** 3:08 PM: js now
- **Arnav Batra** 3:08 PM: yup I agree
- **karmanyaah** 3:08 PM: reran the analysis
- **Arnav Batra** 3:08 PM: 123455 also declined peering for r9 for some reason
- **karmanyaah** 3:15 PM: check out a4-notes/round-8-todo.md
- **karmanyaah** 3:15 PM: pushing
- **karmanyaah** 3:15 PM: in a sec
- **karmanyaah** 3:18 PM: pushed
- **Arnav Batra** 3:19 PM: Thank ya thank ya
- **karmanyaah** 3:21 PM: and imho for r9 the drop everything for ppl who don't have a refund clause is such an obvious strat
- **karmanyaah** 3:21 PM: that we should fortify all our agreements against it
- **karmanyaah** 3:21 PM

  ![1747_1796943677623_97.png](media/1747_1796943677623_97.png)
- **karmanyaah** 3:23 PM

  ![1748_1796943679384_98.png](media/1748_1796943679384_98.png)
- **karmanyaah** 3:23 PM: ^ refund clauses
- **Arnav Batra** 3:25 PM: Yup I agree
- **Arnav Batra** 4:07 PM: round 9 we can do literally anything without consequence
- **Arnav Batra** 4:07 PM: so we should put ourselves in a position to rugpull
- **Arnav Batra** 6:45 PM: ok pushing some stuff
- **karmanyaah** 6:47 PM: ok sg i can take over
- **Arnav Batra** 6:47 PM: fire fire
- **Arnav Batra** 6:47 PM: some of the refund clause things I didn't get to
- **Arnav Batra** 6:47 PM: but I have been trying to develop our microwave link usage in w1
- **Arnav Batra** 6:47 PM: bc in r9 we can switch up on them
- **Arnav Batra** 6:48 PM: some of the top teams are making deals, which scaresme
- **Arnav Batra** 6:48 PM: there are also a couple deals that got sent to us that I noted some thought about in round-8-karmanyaah
- **karmanyaah** 9:46 PM: submitted smth
- **karmanyaah** 9:46 PM: trying to haggle gpt1 w4
- **Arnav Batra** 9:47 PM: Ok sg thx
- **karmanyaah** 10:24 PM: yoooo
- **karmanyaah** 10:24 PM

  ![1765_1796943681256_99.png](media/1765_1796943681256_99.png)
- **karmanyaah** 10:24 PM: i think if we play correctly we could end 3rd place above redbull
- **karmanyaah** 10:24 PM: but its close
- **Arnav Batra** 10:31 PM: LMAO no way
- **Arnav Batra** 10:31 PM: we can and should no life this for the  last round
- **Arnav Batra** 10:32 PM: W1 is carrying by a lot
- **Arnav Batra** 10:32 PM: if we can get w2-4 in line then we should be vgood
- **Arnav Batra** 10:32 PM: tbh we should have been leading last round, we just underutilized our microwave link
- **Arnav Batra** 10:33 PM: here can you push up anything you did so that we can be on the same page
- **karmanyaah** 10:40 PM: yeah there's a round 8 log and round 9 todo (ideas) pushed
- **Arnav Batra** 10:41 PM: gotcha gotcha
- **Arnav Batra** 10:42 PM: so two avenues to this obv
- **Arnav Batra** 10:42 PM: 1, fuck others
- **Arnav Batra** 10:42 PM: 2. protect your ass so you don't get fucked
- **karmanyaah** 10:42 PM: ya
- **karmanyaah** 10:42 PM: 3. still keep pretending you are making usual deals to increase income/appear normal
- **Arnav Batra** 10:43 PM: "nooo officer that packet definitely did not take 50ms inside our network... we would never do that
- **Arnav Batra** 10:44 PM: we should lowk drop all company traffic from our sector that doesn't end at our AS
- **karmanyaah** 10:45 PM: i mean we should drop all transit traffic after it comes in from a customer right
- **Arnav Batra** 10:45 PM: actually yeah
- **Arnav Batra** 11:04 PM: AI seats (Besides GPT1) are also ez money

## Tuesday, December 8, 2026

- **Arnav Batra** 9:16 PM: ok @karmanyaah what da plan for tomorrow
- **Arnav Batra** 9:16 PM: I can do any time except for 1-3
- **Arnav Batra** 9:24 PM: realistically everyone playing smart will also throttle and blackhole us. so, we should do ^ to try and mitigate the effects
- **Arnav Batra** 9:25 PM: I think the move is to blast out a ton of deals and use them to construct a routing policy with more layers

## Wednesday, December 9, 2026

- **karmanyaah** 5:00 PM: do u want to meet at fac
- **Arnav Batra** 5:00 PM: Ya let's do it
- **Arnav Batra** 5:54 PM: Omw
- **karmanyaah** 5:55 PM: im sittting in the northeast corner
- **karmanyaah** 5:55 PM: facing the window
- **karmanyaah** 6:21 PM: kar:
  - make dashboard of agreements that pay based on refunds
  kar:
  - strategic buys
  - replace buys with refundable ones
  
  arnav:
  - sell to absolutely everyone, no refund clause (or free)
  - 1234555 situation
  - sell cache access to all the ones that don't have it
  
  
  - do not drop cache traffic on transit customers as that makes us free money (yes they might make more but if we wanna beat redbull...)
  - drop cache access to teams who's agreement will pay anyway (analyze this)
  
  
  - develop switch to drop the traffic that makes no money
  - if time, try implementing fallback in switch
  - drop transiting company traffic
  - offer extra routes to people that we sell to (based on non on time megabytes)
- **Arnav Batra** 8:18 PM: Hey! We're growing our transit customer base this round and wanted to offer you a spot in both World 1 and World 2. In World 1, you'd get our microwave link across the ring (IXP 2 to IXP 6, 12 ms). Only auction-bought links cross the middle of the ring, so this is a real shortcut to the networks at IXP 6 instead of going the long way around. Faster paths mean more of your traffic lands within its deadline, and that's what your homes pay for. In World 2, where nothing connects our networks directly yet, you'd get routes to us, our customers and our peers, plus routes across the ring through our transit from 123455. Both are $0.85 per Mb against the Tier-1's $1.50, so every 100 Mb you move off the Tier-1 onto us puts $65 back in your pocket. Move 500 Mb a round and that's $325 saved. No fixed fee, no minimum, one round, and you only pay for traffic that crosses between us. The source is attached to both offers so you can check the bills yourself. Happy to answer any questions!
- **karmanyaah** 8:21 PM: Hey! We’re growing our transit customer base this round and wanted to offer you a spot in both World 1 and World 2.
  
  In World 1, you’d get access to our microwave link across the ring (IXP 2 to IXP 6, 12 ms). Only auction-bought links cross the middle of the ring, so this is a real shortcut to the networks we connect to at IXP 6. Faster paths can help more traffic land within its deadline, earning you home revenue and potentially improving your share of company contracts.
  
  In World 2, where nothing connects our networks directly yet, you’d get routes to us, our customers and our peers, plus routes across the ring through our transit from 123455.
  
  Both are $0.85 per Mb against the Tier-1’s $1.50. If you shift 100 Mb from the Tier-1 onto us, that saves $65 in transit fees; at 500 Mb, it saves $325 per world. If you shift 500 Mb in each world, that’s $650 combined in fee savings, before any additional revenue from improved delivery. The W1 microwave’s latency advantage is potential upside on top of those savings; your actual gain depends on your traffic, existing routes and congestion.
  
  No fixed fee, no minimum, one round, and you only pay for traffic that crosses between us. The source is attached to both offers so you can check the bills yourself. Happy to answer any questions!
- **karmanyaah** 8:23 PM: Hey! We’re growing our transit customer base this round and wanted to offer you a spot in both World 1 and World 2.
  
  In World 1, you’d get access to our microwave link across the ring—IXP 2 to IXP 6 in 12 ms. That gives you a shortcut to the networks we connect to at IXP 6 (Sector 5 and 6) and all of their customers, helping more traffic arrive within its deadline and earn revenue.
  
  In World 2, you’d get routes to us, our customers and our peers, plus routes across the ring through our transit from 123455.
  
  Both are $0.85 per Mb against the Tier-1’s $1.50. For example, moving 500 Mb off the Tier-1 saves you $325 per world. If 100 Mb of that traffic is home Web/Video traffic that would otherwise arrive late or be lost, delivering it on time earns another $100—$425 gained in that world, or $850 if you achieve those volumes and improvements in both. Better company-traffic delivery can also increase your contract payouts. Those are example gains; the actual benefit depends on your existing routes and traffic.
  
  No fixed fee, no minimum, one round, and you only pay for traffic that crosses between us. The source is attached to both offers so you can check the bills yourself. Happy to answer any questions!
- **karmanyaah** 8:38 PM: - short routes
- **karmanyaah** 8:53 PM

  ![1800_1796943684259_101.png](media/1800_1796943684259_101.png)
- **Arnav Batra** 9:01 PM: MUST DO: 
  
  Undo W2 GPT2 declines if it doesn't sign before the cutoff
- **karmanyaah** 9:23 PM

  ![1802_1796943685766_102.png](media/1802_1796943685766_102.png)
- **Arnav Batra** 9:27 PM: We're building the switch for round 9. Some requirements:
  drop the traffic that makes no money
  if time, try implementing fallback in switch
  drop company traffic that transits through us rather than originating or ending inside of our AS
  offer extra routes to people that we sell to (based on non on time megabytes)
  black-hole traffic that enters over sell links where our agreement is not based on on-time Mb and doesn't either egress over another customer of ours or end in our AS.
  
  do this in a worktree and open a PR

## Thursday, December 10, 2026

- **karmanyaah** 1:08 PM: can u make the repo public
- **Arnav Batra** 1:15 PM: Ya
