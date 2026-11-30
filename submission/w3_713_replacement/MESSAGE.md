To jknetwork, World 3 (a person sends this by hand on the website).

> Hey jknetwork, JalebiStreet here, about our W3 backup files.
>
> In Round 4 our crossing went down (about 1.7–3.05 s) and we sent our
> traffic to you under #1272. Your switch sent every packet straight back to
> us on the same link it came in on, instead of across your crossing to your
> other town. Our switch then sent it to you again, so packets bounced until
> they were dropped. Of about 30 Mb we handed you, under 2 Mb arrived. The
> queues filled up both ways and our peering traffic with you lost a lot
> too. Our switch has the same flaw, and we're fixing it on our side.
>
> Could you check how your switch picks the exit for a backup packet? A
> packet that arrives on a port should never go back out that same port:
> it should cross to your other hub, or be dropped. The starter switch
> program does this bounce, if you're still running it or something built
> on it.
>
> The bounce also broke #713, the backup we sell you. The meter counted our
> bouncing packets as "your traffic we carried", and #713's refund charged
> us for the lost ones: we paid you $37.44 for a round where we carried
> nothing of yours. No hard feelings, it's how our file was written.
>
> So we're declining #713's renewal and have posted a replacement with the
> same prices. The changes:
> - it only counts traffic in an epoch when your crossing was down and ours
>   was up, so loops can't be billed either way;
> - a late or lost Mb still takes its price off what you pay that round,
>   but the round's total can't go under $0: at worst you pay nothing,
>   and neither of us ever pays the other for failed traffic.
>
> Source is attached to the file. Happy to answer questions.

Optional last paragraph, only if the team declines #1272 too:

> We're also not renewing #1272 (us buying backup from you) for now. Once
> your switch sends backup traffic across your crossing, we'd happily sign
> it again.
