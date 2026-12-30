//! Discord slash commands answered with private (ephemeral) embeds.

use std::sync::Arc;

use needle_discord_metacog::card::{Card, FOOTER, MAX_INPUT_CHARS};
use needle_discord_metacog::flow::{Flow, COMMANDS};
use serenity::all::{
    Command, CommandOptionType, CreateActionRow, CreateButton, CreateCommand, CreateCommandOption,
    CreateEmbed, CreateEmbedFooter, CreateInteractionResponse, CreateInteractionResponseMessage,
    GatewayIntents, Interaction, Ready,
};
use serenity::async_trait;
use serenity::prelude::{Client, Context, EventHandler};

struct Handler(Arc<Flow>);

fn message(card: Card) -> CreateInteractionResponse {
    let buttons: Vec<CreateButton> = card
        .buttons
        .into_iter()
        .map(|(label, id)| CreateButton::new(id).label(label))
        .collect();
    let embed = CreateEmbed::new()
        .title(card.title)
        .description(card.body)
        .fields(card.fields.into_iter().map(|(n, v)| (n, v, false)))
        .footer(CreateEmbedFooter::new(FOOTER));
    let mut reply = CreateInteractionResponseMessage::new().embed(embed).ephemeral(true);
    if !buttons.is_empty() {
        // Discord allows five buttons per row; no question has more than four.
        reply = reply.components(vec![CreateActionRow::Buttons(buttons)]);
    }
    CreateInteractionResponse::Message(reply)
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        let commands = COMMANDS
            .iter()
            .map(|(name, description)| {
                let command = CreateCommand::new(*name).description(*description);
                if *name != "answer" {
                    return command;
                }
                let text = CreateCommandOption::new(CommandOptionType::String, "text", "Your answer")
                    .required(true)
                    .max_length(MAX_INPUT_CHARS as u16);
                command.add_option(text)
            })
            .collect();
        match Command::set_global_commands(&ctx.http, commands).await {
            Ok(_) => println!("discord: ready as {}", ready.user.name),
            Err(e) => eprintln!("discord: command registration failed: {e}"),
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let result = match interaction {
            Interaction::Command(cmd) => {
                let text = cmd.data.options.first().and_then(|o| o.value.as_str()).unwrap_or("");
                let session = format!("discord:{}:{}", cmd.channel_id, cmd.user.id);
                let card = self.0.command(&session, &cmd.data.name, text);
                cmd.create_response(&ctx.http, message(card)).await
            }
            Interaction::Component(press) => {
                let session = format!("discord:{}:{}", press.channel_id, press.user.id);
                let card = self.0.press(&session, &press.data.custom_id);
                press.create_response(&ctx.http, message(card)).await
            }
            _ => return,
        };
        if let Err(e) = result {
            eprintln!("discord: reply failed: {e}");
        }
    }
}

pub async fn run(token: String, flow: Arc<Flow>) {
    // Commands and buttons need no privileged intents or message content access.
    let client = Client::builder(token, GatewayIntents::empty())
        .event_handler(Handler(flow))
        .await;
    let result = match client {
        Ok(mut c) => c.start().await,
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        eprintln!("discord: stopped: {e}");
    }
}
